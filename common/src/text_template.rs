//! Plain-text document templates: `{{path}}` placeholders and
//! `{{#path}}...{{/path}}` sections that repeat for each array item, with
//! paths inside a section relative to the item. Values are literal text,
//! null renders as empty text, and there is no calculation or scripting.
//! A quoted segment is a literal column name. For example, `{{ T."C.No" }}`
//! reads the single key `C.No` on `T`. Unquoted periods separate path segments.
//!
//! A field may give its width in characters: `{{name:10}}` takes at least
//! ten, padded with spaces, so the text after it stays in place. A longer
//! value is written in full.
//!
//! Line breaks work like paragraphs: a single line break in the template
//! joins the lines, an empty line starts a new line, and each further empty
//! line adds one empty line. Values are never changed.
//!
//! The server renders stored templates with this module; clients use the
//! same parser and renderer to read a template's fields, mark its
//! placeholders and preview it. Offsets are byte offsets into the source.

use serde_json::Value;
use std::collections::HashSet;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

pub const VERSION: &str = "plain-text-v1";
const MAX_TEMPLATE_BYTES: usize = 1024 * 1024;
const MAX_OUTPUT_BYTES: usize = 16 * 1024 * 1024;
const MAX_DEPTH: usize = 32;
const MAX_RENDER_STEPS: usize = 1_000_000;
const MAX_WIDTH: usize = 10_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextTemplateError {
    TemplateTooLarge,
    NestedTooDeeply,
    UnclosedPlaceholder,
    MismatchedClosingTag,
    UnclosedCollection,
    ArrayInPath,
    InvalidPath(String),
    InvalidWidth(String),
    NoFields,
    DataNotObject,
    MissingField(String),
    FieldNotScalar(String),
    CollectionNotArray(String),
    OutputTooLarge,
    WorkLimitExceeded,
}

impl Display for TextTemplateError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TemplateTooLarge => formatter.write_str("Text template exceeds the 1 MiB limit"),
            Self::NestedTooDeeply => {
                formatter.write_str("Text template collections are nested too deeply")
            }
            Self::UnclosedPlaceholder => {
                formatter.write_str("Unclosed text template placeholder")
            }
            Self::MismatchedClosingTag => formatter.write_str(
                "Text template collection closing tag does not match its opening tag",
            ),
            Self::UnclosedCollection => formatter.write_str("Unclosed text template collection"),
            Self::ArrayInPath => formatter.write_str("Use a collection section to iterate an array"),
            Self::InvalidPath(message) => formatter.write_str(message),
            Self::InvalidWidth(spec) => write!(
                formatter,
                "Invalid text field width ':{spec}'; use e.g. :10 for at least 10 characters"
            ),
            Self::NoFields => formatter.write_str("A text template must reference at least one field"),
            Self::DataNotObject => formatter.write_str("Document data must be an object"),
            Self::MissingField(path) => write!(formatter, "Missing text template field '{path}'"),
            Self::FieldNotScalar(path) => write!(
                formatter,
                "Text field '{path}' must be a scalar; use a collection section for arrays"
            ),
            Self::CollectionNotArray(path) => {
                write!(formatter, "Text collection '{path}' must be an array")
            }
            Self::OutputTooLarge => formatter.write_str("Rendered text exceeds the 16 MiB limit"),
            Self::WorkLimitExceeded => formatter.write_str("Text rendering exceeded its work limit"),
        }
    }
}

impl Error for TextTemplateError {}

type Result<T> = std::result::Result<T, TextTemplateError>;

/// Where in the source a template error is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub offset: usize,
    pub len: usize,
    pub error: TextTemplateError,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagKind {
    Field,
    Open,
    Close,
}

/// One `{{...}}` in the source. `path` is the full binding path with `[]`
/// for each enclosing collection (`lines[].name`, or `lines[]` for a
/// section); `relative` is the path as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub offset: usize,
    pub len: usize,
    pub kind: TagKind,
    pub path: String,
    pub relative: String,
}

/// Every placeholder read before the first problem, the template's fields,
/// and that problem, if any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outline {
    pub tags: Vec<Tag>,
    pub fields: Vec<String>,
    pub problem: Option<Problem>,
}

/// A piece of rendered output; `field` names the placeholder that produced
/// it, and `missing` marks a placeholder without data in a lenient preview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub text: String,
    pub field: Option<SegmentField>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SegmentField {
    pub path: String,
    pub offset: usize,
    pub len: usize,
    pub missing: bool,
}

#[derive(Debug)]
enum Node {
    Text(String),
    Field {
        path: String,
        full: String,
        /// The least number of characters the value takes.
        width: Option<usize>,
        offset: usize,
        len: usize,
    },
    Collection {
        path: String,
        children: Vec<Node>,
    },
}

/// The template's field paths in first-use order, with `[]` marking each
/// collection, e.g. `invoice.lines[].description`.
pub fn fields(source: &str) -> Result<Vec<String>> {
    let outline = outline(source);
    match outline.problem {
        Some(problem) => Err(problem.error),
        // A template with nothing to fill in is fine while writing it, not when it is used.
        None if outline.fields.is_empty() => Err(TextTemplateError::NoFields),
        None => Ok(outline.fields),
    }
}

/// Reads the template for an editor: it never fails, and reports the first
/// problem with its position next to what was read before it.
pub fn outline(source: &str) -> Outline {
    let mut tags = Vec::new();
    let problem = match parse(source, &mut tags) {
        Ok(nodes) => {
            let mut fields = Vec::new();
            collect_fields(&nodes, &mut fields, &mut HashSet::new());
            return Outline {
                tags,
                fields,
                problem: None,
            };
        }
        Err(problem) => Some(problem),
    };
    Outline {
        tags,
        fields: Vec::new(),
        problem,
    }
}

pub fn render(source: &str, data: &Value) -> Result<String> {
    Ok(render_segments(source, data, false)?
        .into_iter()
        .map(|segment| segment.text)
        .collect())
}

/// Renders for a preview: fields without data become empty `missing`
/// segments and missing collections render no items, instead of failing.
pub fn preview(source: &str, data: &Value) -> Result<Vec<Segment>> {
    render_segments(source, data, true)
}

fn render_segments(source: &str, data: &Value, lenient: bool) -> Result<Vec<Segment>> {
    let nodes = parse(source, &mut Vec::new()).map_err(|problem| problem.error)?;
    if !data.is_object() {
        return Err(TextTemplateError::DataNotObject);
    }
    let mut output = Output {
        segments: Vec::new(),
        bytes: 0,
        remaining: MAX_RENDER_STEPS,
        lenient,
    };
    output.render(&nodes, data)?;
    Ok(output.segments)
}

fn parse(source: &str, tags: &mut Vec<Tag>) -> std::result::Result<Vec<Node>, Problem> {
    if source.len() > MAX_TEMPLATE_BYTES {
        return Err(Problem {
            offset: 0,
            len: 0,
            error: TextTemplateError::TemplateTooLarge,
        });
    }
    let mut cursor = 0;
    parse_nodes(source, &mut cursor, None, "", 0, tags)
}

fn parse_nodes(
    source: &str,
    cursor: &mut usize,
    section: Option<(&str, usize, usize)>,
    prefix: &str,
    depth: usize,
    tags: &mut Vec<Tag>,
) -> std::result::Result<Vec<Node>, Problem> {
    let mut nodes = Vec::new();
    while *cursor < source.len() {
        let Some(offset) = source[*cursor..].find("{{") else {
            nodes.push(Node::Text(line_breaks(&source[*cursor..])));
            *cursor = source.len();
            break;
        };
        let start = *cursor + offset;
        if start > *cursor {
            nodes.push(Node::Text(line_breaks(&source[*cursor..start])));
        }
        let Some(end) = source[start + 2..].find("}}").map(|offset| start + 2 + offset) else {
            return Err(Problem {
                offset: start,
                len: source.len() - start,
                error: TextTemplateError::UnclosedPlaceholder,
            });
        };
        let len = end + 2 - start;
        let at = |error| Problem {
            offset: start,
            len,
            error,
        };
        let tag = source[start + 2..end].trim();
        *cursor = end + 2;
        if let Some(path) = tag.strip_prefix('/') {
            let path = path.trim();
            if section.map(|(open, _, _)| open) != Some(path) {
                return Err(at(TextTemplateError::MismatchedClosingTag));
            }
            tags.push(Tag {
                offset: start,
                len,
                kind: TagKind::Close,
                path: format!("{prefix}{path}[]"),
                relative: path.into(),
            });
            return Ok(nodes);
        }
        if let Some(path) = tag.strip_prefix('#') {
            let path = path.trim();
            if path.contains('"') {
                return Err(at(TextTemplateError::InvalidPath(
                    "Only field names can be quoted".into(),
                )));
            }
            validate_path(path).map_err(at)?;
            if path.ends_with('.') {
                return Err(at(TextTemplateError::InvalidPath(format!(
                    "Invoice template field path '{path}' contains an empty segment"
                ))));
            }
            if depth >= MAX_DEPTH {
                return Err(at(TextTemplateError::NestedTooDeeply));
            }
            tags.push(Tag {
                offset: start,
                len,
                kind: TagKind::Open,
                path: format!("{prefix}{path}[]"),
                relative: path.into(),
            });
            let children = parse_nodes(
                source,
                cursor,
                Some((path, start, len)),
                &format!("{prefix}{path}[]."),
                depth + 1,
                tags,
            )?;
            nodes.push(Node::Collection {
                path: path.into(),
                children,
            });
        } else {
            let after_name = tag.rfind('"').map_or(0, |index| index + 1);
            let (tag, width) = match tag[after_name..].find(':') {
                Some(index) => {
                    let (path, spec) = tag.split_at(after_name + index);
                    (path.trim(), Some(parse_width(spec[1..].trim()).map_err(at)?))
                }
                None => (tag, None),
            };
            validate_path(tag).map_err(at)?;
            let full = format!("{prefix}{tag}");
            tags.push(Tag {
                offset: start,
                len,
                kind: TagKind::Field,
                path: full.clone(),
                relative: tag.into(),
            });
            nodes.push(Node::Field {
                path: tag.into(),
                full,
                width,
                offset: start,
                len,
            });
        }
    }
    if let Some((_, offset, len)) = section {
        return Err(Problem {
            offset,
            len,
            error: TextTemplateError::UnclosedCollection,
        });
    }
    Ok(nodes)
}

/// Drops one line break from every run of them: `\n` joins, `\n\n` is one
/// line break, `\n\n\n` leaves one empty line.
fn line_breaks(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut pending: usize = 0;
    for character in text.chars() {
        if character == '\n' {
            pending += 1;
            continue;
        }
        output.extend(std::iter::repeat_n('\n', pending.saturating_sub(1)));
        pending = 0;
        output.push(character);
    }
    output.extend(std::iter::repeat_n('\n', pending.saturating_sub(1)));
    output
}

/// `10` for at least ten characters.
fn parse_width(spec: &str) -> Result<usize> {
    spec.bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| spec.parse::<usize>().ok())
        .flatten()
        .filter(|chars| (1..=MAX_WIDTH).contains(chars))
        .ok_or_else(|| TextTemplateError::InvalidWidth(spec.into()))
}

fn validate_path(path: &str) -> Result<()> {
    if path.contains('[') || path.contains(']') {
        return Err(TextTemplateError::ArrayInPath);
    }
    crate::typst_contract::collection_paths(path)
        .map(|_| ())
        .map_err(|error| TextTemplateError::InvalidPath(error.to_string()))
}

fn collect_fields(nodes: &[Node], fields: &mut Vec<String>, seen: &mut HashSet<String>) {
    for node in nodes {
        match node {
            Node::Text(_) => {}
            Node::Field { full, .. } => {
                if seen.insert(full.clone()) {
                    fields.push(full.clone());
                }
            }
            Node::Collection { children, .. } => collect_fields(children, fields, seen),
        }
    }
}

fn resolve<'a>(data: &'a Value, path: &str) -> Option<&'a Value> {
    let segments = crate::typst_contract::path_segments(path).ok()?;
    segments.iter().try_fold(data, |value, segment| value.as_object()?.get(segment))
}

struct Output {
    segments: Vec<Segment>,
    bytes: usize,
    remaining: usize,
    lenient: bool,
}

impl Output {
    fn step(&mut self) -> Result<()> {
        self.remaining = self
            .remaining
            .checked_sub(1)
            .ok_or(TextTemplateError::WorkLimitExceeded)?;
        Ok(())
    }

    fn push(&mut self, text: String, field: Option<SegmentField>) -> Result<()> {
        if text.len() > MAX_OUTPUT_BYTES.saturating_sub(self.bytes) {
            return Err(TextTemplateError::OutputTooLarge);
        }
        self.bytes += text.len();
        self.segments.push(Segment { text, field });
        Ok(())
    }

    fn render(&mut self, nodes: &[Node], data: &Value) -> Result<()> {
        for node in nodes {
            self.step()?;
            match node {
                Node::Text(text) => self.push(text.clone(), None)?,
                Node::Field {
                    path,
                    full,
                    width,
                    offset,
                    len,
                } => {
                    let field = |missing| {
                        Some(SegmentField {
                            path: full.clone(),
                            offset: *offset,
                            len: *len,
                            missing,
                        })
                    };
                    let text = match resolve(data, path) {
                        None if self.lenient => {
                            self.push(String::new(), field(true))?;
                            continue;
                        }
                        None => return Err(TextTemplateError::MissingField(path.clone())),
                        Some(Value::Null) => String::new(),
                        Some(Value::String(text)) => text.clone(),
                        Some(value @ (Value::Bool(_) | Value::Number(_))) => value.to_string(),
                        Some(value @ Value::Object(_)) => {
                            let money = crate::iso_money::serde::deserialize(value)
                                .map_err(|_| TextTemplateError::FieldNotScalar(path.clone()))?;
                            crate::iso_money::money_text(&money)
                        }
                        Some(_) => return Err(TextTemplateError::FieldNotScalar(path.clone())),
                    };
                    // Rust pads by characters, so `Č` takes one place.
                    let text = match width {
                        Some(width) => format!("{text:<width$}"),
                        None => text,
                    };
                    self.push(text, field(false))?;
                }
                Node::Collection { path, children } => {
                    let items = match resolve(data, path) {
                        None if self.lenient => continue,
                        None => return Err(TextTemplateError::MissingField(path.clone())),
                        Some(value) => value
                            .as_array()
                            .ok_or_else(|| TextTemplateError::CollectionNotArray(path.clone()))?,
                    };
                    for item in items {
                        self.step()?;
                        self.render(children, item)?;
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn nested_collections_have_stable_binding_paths_and_render_relative_fields() {
        let source = "Invoice {{invoice.number}}\n\n{{#invoice.lines}}{{description}}: {{quantity}}\n\n{{#taxes}}{{name}} {{amount}}\n\n{{/taxes}}{{/invoice.lines}}Total {{total}}";
        assert_eq!(
            fields(source).unwrap(),
            [
                "invoice.number",
                "invoice.lines[].description",
                "invoice.lines[].quantity",
                "invoice.lines[].taxes[].name",
                "invoice.lines[].taxes[].amount",
                "total"
            ]
        );
        assert_eq!(render(source, &json!({
            "invoice": {"number": "2026-1", "lines": [
                {"description": "Čaj", "quantity": 2, "taxes": [{"name": "VAT", "amount": "1.20"}]},
                {"description": "Milk", "quantity": 1, "taxes": []}
            ]}, "total": "10.20"
        })).unwrap(), "Invoice 2026-1\nČaj: 2\nVAT 1.20\nMilk: 1\nTotal 10.20");
    }

    #[test]
    fn a_line_break_joins_and_each_empty_line_is_one_line_break() {
        let source = "A\nB\n\nC\n\n\nD {{x}}\n{{#rows}}\n{{y}}\n\n{{/rows}}\n\nE\n\n";
        assert_eq!(
            render(source, &json!({"x": "x\ny", "rows": [{"y": 1}, {"y": 2}]})).unwrap(),
            "AB\nC\n\nD x\ny1\n2\n\nE\n"
        );
    }

    #[test]
    fn malformed_templates_and_missing_data_are_rejected() {
        for source in [
            "{{",
            "{{}}",
            "{{/lines}}",
            "{{#lines}}{{name}}",
            "{{#lines}}{{name}}{{/other}}",
            "{{items[].name}}",
        ] {
            assert!(fields(source).is_err(), "{source}");
        }
        assert!(render("{{customer.name}}", &json!({"customer": {}})).is_err());
        assert!(render("{{#lines}}{{name}}{{/lines}}", &json!({"lines": "wrong"})).is_err());
        assert!(render("{{lines}}", &json!({"lines": []})).is_err());
    }

    #[test]
    fn money_fields_render_the_padded_amount_without_rounding_or_repeating_the_currency() {
        let data = json!({"lines": [
            {"price": {"amount": "10.5", "currency": "EUR"}},
            {"price": {"amount": "10.555", "currency": "EUR"}},
            {"price": {"amount": "100", "currency": "JPY"}},
            {"price": {"amount": "1.5", "currency": "KWD"}},
            {"price": null}
        ]});
        assert_eq!(render("{{#lines}}[{{price:5}}]{{/lines}}", &data).unwrap(),
            "[10.50][10.555][100  ][1.500][     ]");
        let data = json!({"price": {"amount": "10.5", "currency": "EUR"}});
        assert_eq!(render("{{price.currency}}", &data).unwrap(), "EUR");
    }

    #[test]
    fn money_fields_reject_other_objects_and_invalid_currencies() {
        for value in [
            json!({"amount": "5"}),
            json!({"amount": "5", "currency": "BAD_CODE"}),
            json!({"amount": "5", "currency": "EUR", "other": true}),
            json!({"name": "customer"}),
        ] {
            assert_eq!(render("{{price}}", &json!({"price": value})),
                Err(TextTemplateError::FieldNotScalar("price".into())));
        }
    }

    #[test]
    fn rendering_empty_values_still_has_a_work_limit() {
        let nodes = parse("{{#items}}{{value}}{{/items}}", &mut Vec::new()).unwrap();
        let data = json!({"items": [{"value": null}, {"value": null}]});
        let mut output = Output {
            segments: Vec::new(),
            bytes: 0,
            remaining: 3,
            lenient: false,
        };
        assert_eq!(
            output.render(&nodes, &data).unwrap_err(),
            TextTemplateError::WorkLimitExceeded
        );
    }

    #[test]
    fn repeated_fields_are_one_binding_and_values_are_literal_text() {
        let source = "{{name}} / {{name}} {{optional}}";
        assert_eq!(fields(source).unwrap(), ["name", "optional"]);
        assert_eq!(
            render(source, &json!({"name": "<A>{{secret}}", "optional": null})).unwrap(),
            "<A>{{secret}} / <A>{{secret}} "
        );
    }

    #[test]
    fn widths_pad_short_values_and_keep_long_ones_whole() {
        let source = "[{{ firma:5 }}][{{ #rows }}{{ x : 3 }}|{{ /rows }}]";
        assert_eq!(fields(source).unwrap(), ["firma", "rows[].x"]);
        assert_eq!(
            render(source, &json!({"firma": "Čaj", "rows": [{"x": "abcd"}, {"x": null}]})).unwrap(),
            "[Čaj  ][abcd|   |]"
        );
        for spec in ["", "0", "x", "<3", "-1", "+3", "10001"] {
            assert_eq!(
                fields(&format!("{{{{firma:{spec}}}}}")),
                Err(TextTemplateError::InvalidWidth(spec.into())),
                "{spec}"
            );
        }
    }

    #[test]
    fn plain_text_previews_but_cannot_be_used() {
        let outline = super::outline("FAKTURA");
        assert!(outline.problem.is_none());
        assert!(outline.fields.is_empty());
        assert_eq!(super::fields("FAKTURA"), Err(TextTemplateError::NoFields));
    }

    #[test]
    fn outline_places_tags_and_the_first_problem() {
        let source = "A {{cislo}}\n{{#polozky}}{{nazov}}{{/polozka}}";
        let outline = outline(source);
        let kinds: Vec<_> = outline
            .tags
            .iter()
            .map(|tag| (tag.kind, tag.path.as_str(), &source[tag.offset..tag.offset + tag.len]))
            .collect();
        assert_eq!(
            kinds,
            [
                (TagKind::Field, "cislo", "{{cislo}}"),
                (TagKind::Open, "polozky[]", "{{#polozky}}"),
                (TagKind::Field, "polozky[].nazov", "{{nazov}}"),
            ]
        );
        let problem = outline.problem.unwrap();
        assert_eq!(problem.error, TextTemplateError::MismatchedClosingTag);
        assert_eq!(&source[problem.offset..problem.offset + problem.len], "{{/polozka}}");
        assert!(outline.fields.is_empty());

        let unclosed = super::outline("x {{#polozky}}{{nazov}}");
        let problem = unclosed.problem.unwrap();
        assert_eq!(problem.error, TextTemplateError::UnclosedCollection);
        assert_eq!(problem.offset, 2);
    }

    #[test]
    fn preview_marks_where_each_value_came_from_and_tolerates_missing_data() {
        let source = "{{cislo}}|{{adresar.Nazov}}|{{#polozky}}{{nazov}};{{/polozky}}";
        let segments = preview(source, &json!({"cislo": "7", "polozky": [{"nazov": "Čaj"}]})).unwrap();
        let shown: Vec<_> = segments
            .iter()
            .map(|segment| {
                (
                    segment.text.as_str(),
                    segment.field.as_ref().map(|field| (field.path.as_str(), field.missing)),
                )
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("7", Some(("cislo", false))),
                ("|", None),
                ("", Some(("adresar.Nazov", true))),
                ("|", None),
                ("Čaj", Some(("polozky[].nazov", false))),
                (";", None),
            ]
        );
        let field = segments[0].field.as_ref().unwrap();
        assert_eq!(&source[field.offset..field.offset + field.len], "{{cislo}}");
        assert!(preview("{{#polozky}}{{nazov}}{{/polozky}}", &json!({})).unwrap().is_empty());
        assert!(render(source, &json!({"cislo": "7", "polozky": []})).is_err());
    }

    #[test]
    fn supports_trailing_and_internal_dots_in_column_names() {
        let source = "Tel: {{ adresar.tel. }} / FA: {{ Zakazka.C.Faktury }} / {{ #polozky }}{{ Tovar.DPH % }}{{ /polozky }}";
        assert_eq!(
            fields(source).unwrap(),
            ["adresar.tel.", "Zakazka.C.Faktury", "polozky[].Tovar.DPH %"]
        );
        assert_eq!(
            render(
                source,
                &json!({
                    "adresar": {"tel.": "+421 900 111 222"},
                    "Zakazka": {"C": {"Faktury": "1508"}},
                    "polozky": [{"Tovar": {"DPH %": "23"}}]
                })
            )
            .unwrap(),
            "Tel: +421 900 111 222 / FA: 1508 / 23"
        );
        assert_eq!(
            render(
                r#"{{ Zakazka."C.Faktury" }}"#,
                &json!({"Zakazka": {"C": "other", "C.Faktury": "1508"}})
            )
            .unwrap(),
            "1508"
        );
        assert!(fields("{{ #rows. }}{{ x }}{{ /rows. }}").is_err());
    }

    #[test]
    fn quoted_columns_are_literal_even_beside_nested_fields() {
        let source = r#"{{#items}}{{ T."C.No" }} {{ T.C.No }} [{{ T."Ref: \"a\".":3 }}]{{/items}}"#;
        let data = json!({"items": [{"T": {"C.No": "literal", "C": {"No": "nested"}, "Ref: \"a\".": "x"}}]});
        assert_eq!(render(source, &data).unwrap(), "literal nested [x  ]");
        assert_eq!(fields(source).unwrap()[0], r#"items[].T."C.No""#);
        assert_eq!(
            render(r#"{{ T."Buyer.Id"."Ref." }}"#, &json!({"T": {"Buyer.Id": {"Ref.": "1508"}}})).unwrap(),
            "1508"
        );
        for invalid in [r#"{{ T."C.No }}"#, r#"{{ T."" }}"#, r#"{{ T."C"No }}"#] {
            assert!(fields(invalid).is_err());
        }
    }
}
