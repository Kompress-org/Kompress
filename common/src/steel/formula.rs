//! Steel scripts as the readable math a user sees on a column.
//!
//! The server suggests a script's display equation with [`readable_formula`]
//! when its author gives none, and clients fall back to it for scripts stored
//! without one. [`preview_equation`] and [`formula_preview`] fit an equation
//! on the one line a column summary has room for.

use crate::script_operations::LedgerEffectOperation;
use crate::steel::references::expand_script_reference_shorthand;

const FORMULA_PREVIEW_LENGTH: usize = 64;

/// One ledger-effect call found in a Steel script (`quantity-add`,
/// `quantity-subtract`, `boolean-contribute`, `enum-push`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptLedgerEffectRef {
    pub operation: LedgerEffectOperation,
    pub link_column: String,
    pub target_column: String,
}

/// Lists every ledger-effect call inside `script`, expanding shorthand first.
pub fn script_ledger_effects(script: &str, current_table: &str) -> Vec<ScriptLedgerEffectRef> {
    let expanded = expand_script_reference_shorthand(script, current_table);
    let Some(forms) = parse_forms(&expanded) else {
        return Vec::new();
    };
    let mut effects = Vec::new();
    for form in &forms {
        collect_ledger_effects(form, &mut effects);
    }
    effects
}

fn collect_ledger_effects(sexp: &Sexp, into: &mut Vec<ScriptLedgerEffectRef>) {
    let Sexp::List { items, .. } = sexp else {
        return;
    };
    if let [Sexp::Atom(head), Sexp::Str { value: link, .. }, Sexp::Str { value: column, .. }, ..] =
        items.as_slice()
    {
        let operation = match head.as_str() {
            "quantity-add" => Some(LedgerEffectOperation::Add),
            "quantity-subtract" => Some(LedgerEffectOperation::Subtract),
            "boolean-contribute" => Some(LedgerEffectOperation::Boolean),
            "enum-push" => Some(LedgerEffectOperation::Enum),
            _ => None,
        };
        if let Some(operation) = operation
            && !link.is_empty()
            && !column.is_empty()
        {
            let effect = ScriptLedgerEffectRef {
                operation,
                link_column: link.clone(),
                target_column: column.clone(),
            };
            if !into.contains(&effect) {
                into.push(effect);
            }
        }
    }
    for item in items {
        collect_ledger_effects(item, into);
    }
}

/// `script`, calculated on `current_table`, as readable math: column reads
/// become column names, arithmetic and comparisons become infix, and `if` and
/// `let` are laid out on lines. A form it does not know stays as compact
/// script text.
pub fn readable_formula(script: &str, current_table: &str) -> String {
    render_script(script, current_table, Layout::Lines)
        .map(|rendered| rendered.text)
        .unwrap_or_else(|| collapse_whitespace(script))
}

/// [`readable_formula`] on one line when it reads as math and fits in 64
/// characters; empty otherwise, so a client lists the script's inputs instead.
pub fn formula_preview(script: &str, current_table: &str) -> String {
    match render_script(script, current_table, Layout::Inline) {
        Some(rendered) if !rendered.raw => {
            let line = collapse_whitespace(&rendered.text);
            if line.chars().count() <= FORMULA_PREVIEW_LENGTH {
                line
            } else {
                String::new()
            }
        }
        _ => String::new(),
    }
}

/// The display equation suggested for `script` when its author gives none:
/// [`readable_formula`] when the script reads as math, empty when it is a form
/// [`readable_formula`] only repeats as script text.
pub fn suggested_equation(script: &str, current_table: &str) -> String {
    match render_script(script, current_table, Layout::Lines) {
        Some(rendered) if !rendered.raw => rendered.text,
        _ => String::new(),
    }
}

fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One parsed Steel form.
enum Sexp {
    Atom(String),
    /// A string literal: its source text with quotes, and its contents.
    Str {
        raw: String,
        value: String,
    },
    /// A list opened with `(` or `[`.
    List {
        open: char,
        items: Vec<Sexp>,
    },
}

/// The top-level forms of `source`; `None` when it does not parse.
fn parse_forms(source: &str) -> Option<Vec<Sexp>> {
    let mut chars = source.chars().peekable();
    let mut stack: Vec<(char, Vec<Sexp>)> = vec![(' ', Vec::new())];
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {}
            ';' => while chars.next_if(|&next| next != '\n').is_some() {},
            '(' | '[' => stack.push((c, Vec::new())),
            ')' | ']' => {
                let expected = if c == ')' { '(' } else { '[' };
                if stack.len() < 2 || stack.last()?.0 != expected {
                    return None;
                }
                let (open, items) = stack.pop()?;
                stack.last_mut()?.1.push(Sexp::List { open, items });
            }
            '"' => {
                let mut raw = String::from('"');
                let mut value = String::new();
                loop {
                    let next = chars.next()?;
                    raw.push(next);
                    match next {
                        '"' => break,
                        '\\' => {
                            let escaped = chars.next()?;
                            raw.push(escaped);
                            value.push(match escaped {
                                'n' => '\n',
                                't' => '\t',
                                other => other,
                            });
                        }
                        other => value.push(other),
                    }
                }
                stack.last_mut()?.1.push(Sexp::Str { raw, value });
            }
            _ => {
                let mut atom = String::from(c);
                while let Some(next) = chars.next_if(|&next| {
                    !next.is_whitespace() && !matches!(next, '(' | ')' | '[' | ']' | '"' | ';')
                }) {
                    atom.push(next);
                }
                stack.last_mut()?.1.push(Sexp::Atom(atom));
            }
        }
    }
    if stack.len() != 1 {
        return None;
    }
    let (_, forms) = stack.pop()?;
    (!forms.is_empty()).then_some(forms)
}

/// `sexp` as compact script text.
fn compact(sexp: &Sexp) -> String {
    match sexp {
        Sexp::Atom(atom) => atom.clone(),
        Sexp::Str { raw, .. } => raw.clone(),
        Sexp::List { open, items } => {
            let close = if *open == '[' { ']' } else { ')' };
            let inner = items.iter().map(compact).collect::<Vec<_>>().join(" ");
            format!("{open}{inner}{close}")
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    /// `if` and `let` spread over lines when long.
    Lines,
    /// Everything on one line.
    Inline,
}

/// How tightly a rendered expression binds, loosest first.
const PREC_BLOCK: u8 = 0;
const PREC_OR: u8 = 1;
const PREC_AND: u8 = 2;
const PREC_NOT: u8 = 3;
const PREC_COMPARE: u8 = 4;
const PREC_ADD: u8 = 5;
const PREC_MUL: u8 = 6;
const PREC_POW: u8 = 7;
const PREC_NEG: u8 = 8;
const PREC_ATOM: u8 = 9;

struct Rendered {
    text: String,
    prec: u8,
    /// Whether this is an unknown form kept as script text.
    raw: bool,
}

fn atom(text: String) -> Rendered {
    Rendered {
        text,
        prec: PREC_ATOM,
        raw: false,
    }
}

fn render_script(script: &str, current_table: &str, layout: Layout) -> Option<Rendered> {
    let forms = parse_forms(script)?;
    let formatter = FormulaFormatter {
        current_table,
        layout,
    };
    let mut rendered: Vec<Rendered> = forms.iter().map(|form| formatter.render(form)).collect();
    if rendered.len() == 1 {
        return rendered.pop();
    }
    Some(Rendered {
        raw: rendered.iter().any(|part| part.raw),
        text: formatter.join_lines(rendered.into_iter().map(|part| part.text)),
        prec: PREC_BLOCK,
    })
}

/// The contents of a string literal naming a table, column or operation.
fn string_arg(sexp: &Sexp) -> Option<&str> {
    match sexp {
        Sexp::Str { value, .. } => Some(value.as_str()),
        _ => None,
    }
}

/// `text` with every line after the first indented by `width` spaces.
fn indent_rest(text: &str, width: usize) -> String {
    text.replace('\n', &format!("\n{}", " ".repeat(width)))
}

struct FormulaFormatter<'a> {
    current_table: &'a str,
    layout: Layout,
}

impl FormulaFormatter<'_> {
    fn render(&self, sexp: &Sexp) -> Rendered {
        match sexp {
            Sexp::Atom(text) => atom(text.strip_prefix('@').unwrap_or(text).to_string()),
            Sexp::Str { raw, .. } => atom(raw.clone()),
            Sexp::List { items, .. } => self.render_list(items).unwrap_or_else(|| Rendered {
                text: compact(sexp),
                prec: PREC_ATOM,
                raw: true,
            }),
        }
    }

    fn join_lines(&self, lines: impl IntoIterator<Item = String>) -> String {
        let separator = match self.layout {
            Layout::Lines => "\n",
            Layout::Inline => "; ",
        };
        lines.into_iter().collect::<Vec<_>>().join(separator)
    }

    fn render_list(&self, items: &[Sexp]) -> Option<Rendered> {
        let (Sexp::Atom(head), args) = items.split_first()? else {
            return None;
        };
        match head.as_str() {
            "steel_get_own_column" => {
                let [column] = args else {
                    return None;
                };
                Some(atom(string_arg(column)?.to_string()))
            }
            "steel_get_linked_column" => {
                let [link, column] = args else {
                    return None;
                };
                Some(atom(format!("{}.{}", string_arg(link)?, string_arg(column)?)))
            }
            "steel_get_column" => {
                let [table, column] = args else {
                    return None;
                };
                let (table, column) = (string_arg(table)?, string_arg(column)?);
                Some(atom(if table == self.current_table {
                    column.to_string()
                } else {
                    format!("{table}.{column}")
                }))
            }
            "steel_related_aggregate" => {
                let [operation, table, column, ..] = args else {
                    return None;
                };
                Some(atom(format!(
                    "{}({}.{})",
                    string_arg(operation)?.to_lowercase(),
                    string_arg(table)?,
                    string_arg(column)?
                )))
            }
            "steel_related_count_rows" => {
                Some(atom(format!("count({})", string_arg(args.first()?)?)))
            }
            "steel_related_exists" => Some(atom(format!("exists({})", string_arg(args.first()?)?))),
            "decimal" => {
                let [value] = args else {
                    return None;
                };
                Some(match string_arg(value) {
                    Some(number) if !number.is_empty() => atom(number.to_string()),
                    _ => self.render(value),
                })
            }
            "money-new" => {
                let [currency, amount] = args else {
                    return None;
                };
                let currency = string_arg(currency)?;
                Some(atom(format!(
                    "{} {currency}",
                    self.operand(amount, PREC_NEG, false)
                )))
            }
            "money-amount" => {
                let [money, _currency] = args else {
                    return None;
                };
                Some(self.render(money))
            }
            "decimal-abs" | "money-abs" => {
                let [operand] = args else {
                    return None;
                };
                Some(atom(format!("abs({})", self.render(operand).text)))
            }
            "decimal-sqrt" => {
                let [operand] = args else {
                    return None;
                };
                Some(atom(format!("sqrt({})", self.render(operand).text)))
            }
            "decimal-round" => match args {
                [value] => Some(atom(format!("round({})", self.render(value).text))),
                [value, digits] => Some(atom(format!(
                    "round({}, {})",
                    self.render(value).text,
                    self.render(digits).text
                ))),
                _ => None,
            },
            "decimal-min" | "decimal-max" => {
                if args.is_empty() {
                    return None;
                }
                let name = head.strip_prefix("decimal-").unwrap_or(head);
                let rendered = args
                    .iter()
                    .map(|arg| self.render(arg).text)
                    .collect::<Vec<_>>()
                    .join(", ");
                Some(atom(format!("{name}({rendered})")))
            }
            "decimal-pow" => {
                let [base, exponent] = args else {
                    return None;
                };
                Some(Rendered {
                    text: format!(
                        "{} ^ {}",
                        self.operand(base, PREC_POW, true),
                        self.operand(exponent, PREC_POW, false)
                    ),
                    prec: PREC_POW,
                    raw: false,
                })
            }
            "decimal-add" | "money-add" | "+" => self.infix(args, "+", PREC_ADD, true),
            "decimal-sub" | "-" if args.len() == 1 => Some(self.negate(&args[0])),
            "decimal-sub" | "money-sub" | "-" => self.infix(args, "-", PREC_ADD, false),
            "decimal-mul" | "money-mul" | "*" => self.infix(args, "×", PREC_MUL, true),
            "decimal-div" | "money-div" | "/" => self.infix(args, "/", PREC_MUL, false),
            "decimal-eq" | "money-eq" | "=" | "equal?" => {
                self.infix(args, "=", PREC_COMPARE, false)
            }
            "decimal-lt" | "money-lt" | "<" => self.infix(args, "<", PREC_COMPARE, false),
            "decimal-gt" | "money-gt" | ">" => self.infix(args, ">", PREC_COMPARE, false),
            "decimal-le" | "decimal-lte" | "money-lte" | "<=" => {
                self.infix(args, "≤", PREC_COMPARE, false)
            }
            "decimal-ge" | "decimal-gte" | "money-gte" | ">=" => {
                self.infix(args, "≥", PREC_COMPARE, false)
            }
            "and" => self.infix(args, "and", PREC_AND, true),
            "or" => self.infix(args, "or", PREC_OR, true),
            "decimal-neg" => {
                let [operand] = args else {
                    return None;
                };
                Some(self.negate(operand))
            }
            "not" => {
                let [operand] = args else {
                    return None;
                };
                Some(Rendered {
                    text: format!("not {}", self.operand(operand, PREC_NOT, false)),
                    prec: PREC_NOT,
                    raw: false,
                })
            }
            "if" => self.conditional(args),
            "let" | "let*" => self.bindings(args),
            _ => None,
        }
    }

    /// `arg` rendered as an operand of an operator binding at `prec`, in
    /// parentheses when it binds looser, or equally and `strict`.
    fn operand(&self, arg: &Sexp, prec: u8, strict: bool) -> String {
        let rendered = self.render(arg);
        if rendered.prec < prec || (strict && rendered.prec == prec) {
            format!("({})", rendered.text)
        } else {
            rendered.text
        }
    }

    /// `args` joined by `symbol`; an `associative` operator leaves an operand
    /// binding as tightly as itself unparenthesized on either side.
    fn infix(&self, args: &[Sexp], symbol: &str, prec: u8, associative: bool) -> Option<Rendered> {
        match args {
            [] => None,
            [only] if associative => Some(self.render(only)),
            [_] => None,
            _ => Some(Rendered {
                text: args
                    .iter()
                    .enumerate()
                    .map(|(position, arg)| self.operand(arg, prec, position > 0 && !associative))
                    .collect::<Vec<_>>()
                    .join(format!(" {symbol} ").as_str()),
                prec,
                raw: false,
            }),
        }
    }

    fn negate(&self, operand: &Sexp) -> Rendered {
        let mut text = self.operand(operand, PREC_NEG, false);
        if text.starts_with('-') {
            text = format!("({text})");
        }
        Rendered {
            text: format!("-{text}"),
            prec: PREC_NEG,
            raw: false,
        }
    }

    fn conditional(&self, args: &[Sexp]) -> Option<Rendered> {
        let (condition, then, otherwise) = match args {
            [condition, then] => (condition, then, None),
            [condition, then, otherwise] => (condition, then, Some(otherwise)),
            _ => return None,
        };
        let parts: Vec<Rendered> = [Some(condition), Some(then), otherwise]
            .into_iter()
            .flatten()
            .map(|part| self.render(part))
            .collect();
        // On one line a nested block needs parentheses to show where it ends.
        let inline: Vec<String> = parts
            .iter()
            .map(|part| match part.prec {
                PREC_BLOCK => format!("({})", part.text),
                _ => part.text.clone(),
            })
            .collect();
        let mut single = format!("if {} then {}", inline[0], inline[1]);
        if let Some(otherwise) = inline.get(2) {
            single.push_str(&format!(" else {otherwise}"));
        }
        let text = if self.layout == Layout::Inline
            || (!single.contains('\n') && single.chars().count() <= FORMULA_PREVIEW_LENGTH)
        {
            single
        } else {
            let mut text = format!(
                "if {}\n  then {}",
                indent_rest(&parts[0].text, 3),
                indent_rest(&parts[1].text, 7)
            );
            if let Some(otherwise) = parts.get(2) {
                text.push_str(&format!("\n  else {}", indent_rest(&otherwise.text, 7)));
            }
            text
        };
        Some(Rendered {
            text,
            prec: PREC_BLOCK,
            raw: false,
        })
    }

    fn bindings(&self, args: &[Sexp]) -> Option<Rendered> {
        let [
            Sexp::List {
                items: bindings, ..
            },
            body @ ..,
        ] = args
        else {
            return None;
        };
        if body.is_empty() {
            return None;
        }
        let mut lines = Vec::new();
        for binding in bindings {
            let Sexp::List { items: pair, .. } = binding else {
                return None;
            };
            let [Sexp::Atom(name), value] = pair.as_slice() else {
                return None;
            };
            let value = self.render(value).text;
            lines.push(format!(
                "{name} = {}",
                indent_rest(&value, name.chars().count() + 3)
            ));
        }
        lines.extend(body.iter().map(|expr| self.render(expr).text));
        Some(Rendered {
            text: self.join_lines(lines),
            prec: PREC_BLOCK,
            raw: false,
        })
    }
}

/// `equation` -- one a user wrote, or one [`readable_formula`] suggested --
/// on one line when it fits in 64 characters; empty otherwise. A line that
/// continues the one above it (it starts indented, like `then` and `else`)
/// joins it with a space; separate lines join with `; `, as
/// [`formula_preview`] lays out bindings.
pub fn preview_equation(equation: &str) -> String {
    let mut line = String::new();
    for part in equation.lines() {
        let text = collapse_whitespace(part);
        if text.is_empty() {
            continue;
        }
        if !line.is_empty() {
            let continues = part.starts_with(char::is_whitespace);
            line.push_str(if continues { " " } else { "; " });
        }
        line.push_str(&text);
    }
    if line.chars().count() <= FORMULA_PREVIEW_LENGTH {
        line
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readable_formula_names_columns_and_infixes_arithmetic() {
        let line_total = r#"(decimal-mul (steel_get_column "Tovar" "Cena") (steel_get_column "Tovar" "Mnozstvo"))"#;
        assert_eq!(readable_formula(line_total, "Tovar"), "Cena × Mnozstvo");
        assert_eq!(formula_preview(line_total, "Tovar"), "Cena × Mnozstvo");
        assert_eq!(
            readable_formula(line_total, "Faktura"),
            "Tovar.Cena × Tovar.Mnozstvo"
        );
        assert_eq!(readable_formula("  (+ a\n\t  b)  ", "t"), "a + b");
        assert_eq!(readable_formula("(- @price)", "t"), "-price");
        assert_eq!(readable_formula("(decimal-neg (+ a b))", "t"), "-(a + b)");
        assert_eq!(
            readable_formula("(and (not (or a b)) (<= @t.x 3))", "t"),
            "not (a or b) and t.x ≤ 3"
        );
        assert_eq!(
            readable_formula(r#"(= @currency "EUR")"#, "t"),
            r#"currency = "EUR""#
        );
        assert_eq!(
            readable_formula(r#"(steel_related_aggregate "SUM" "lines" "amount")"#, "t"),
            "sum(lines.amount)"
        );
        assert_eq!(
            readable_formula(r#"(steel_related_count_rows "lines" "order")"#, "t"),
            "count(lines)"
        );
        assert_eq!(
            readable_formula(r#"(steel_related_exists "lines")"#, "t"),
            "exists(lines)"
        );
    }

    #[test]
    fn readable_formula_parenthesizes_only_for_precedence() {
        assert_eq!(readable_formula("(* (+ a b) c)", "t"), "(a + b) × c");
        assert_eq!(formula_preview("(* (+ a b) c)", "t"), "(a + b) × c");
        assert_eq!(readable_formula("(* a (* b c))", "t"), "a × b × c");
        assert_eq!(readable_formula("(- a (- b c))", "t"), "a - (b - c)");
        assert_eq!(readable_formula("(- (- a b) c)", "t"), "a - b - c");
        assert_eq!(readable_formula("(/ a (* b c))", "t"), "a / (b × c)");
    }

    #[test]
    fn readable_formula_lays_out_conditionals_and_bindings() {
        let average = r#"(if (decimal-eq (steel_get_column "Skladova_karta" "Mnozstvo") 0) 0 (decimal-div (steel_get_column "Skladova_karta" "Hodnota") (steel_get_column "Skladova_karta" "Mnozstvo")))"#;
        let expected = "if Mnozstvo = 0 then 0 else Hodnota / Mnozstvo";
        assert_eq!(readable_formula(average, "Skladova_karta"), expected);
        assert_eq!(formula_preview(average, "Skladova_karta"), expected);

        assert_eq!(
            readable_formula("(if a (if b 1 2) 3)", "t"),
            "if a then (if b then 1 else 2) else 3"
        );

        let long = r#"(if (decimal-ge (steel_get_column "Faktura" "Suma") (steel_related_aggregate "SUM" "Polozky" "Suma")) (decimal-mul (steel_get_column "Faktura" "Suma") (steel_get_column "Odberatel" "Koeficient")) "EUR")"#;
        assert_eq!(
            readable_formula(long, "Faktura"),
            "if Suma ≥ sum(Polozky.Suma)\n  then Suma × Odberatel.Koeficient\n  else \"EUR\""
        );
        assert_eq!(formula_preview(long, "Faktura"), "");

        assert_eq!(
            readable_formula("(let ((x (* a 2))) (+ x 1))", "t"),
            "x = a × 2\nx + 1"
        );
        assert_eq!(
            formula_preview("(let ((x (* a 2))) (+ x 1))", "t"),
            "x = a × 2; x + 1"
        );
    }

    #[test]
    fn long_script_has_no_preview_but_a_full_readable_formula() {
        let discounted = r#"
            (let ((zaklad (decimal-mul (steel_get_column "Faktura" "Cena") (steel_get_column "Faktura" "Mnozstvo")))
                  (zlava (steel_get_column "Odberatel" "Zlava")))
              (if (decimal-gt zlava 0)
                  (decimal-sub zaklad (decimal-div (decimal-mul zaklad zlava) 100))
                  zaklad))"#;
        assert_eq!(
            readable_formula(discounted, "Faktura"),
            "zaklad = Cena × Mnozstvo\n\
             zlava = Odberatel.Zlava\n\
             if zlava > 0 then zaklad - zaklad × zlava / 100 else zaklad"
        );
        assert_eq!(formula_preview(discounted, "Faktura"), "");
    }

    #[test]
    fn unknown_forms_stay_as_compact_script() {
        let custom = "(custom-fn (* a\n b) 2)";
        assert_eq!(readable_formula(custom, "t"), "(custom-fn (* a b) 2)");
        assert_eq!(formula_preview(custom, "t"), "");
        let inner = "(+ (custom-fn a 2) b)";
        assert_eq!(readable_formula(inner, "t"), "(custom-fn a 2) + b");
        assert_eq!(formula_preview(inner, "t"), "(custom-fn a 2) + b");
        assert_eq!(readable_formula("(+ a\n b", "t"), "(+ a b");
        assert_eq!(formula_preview("(+ a\n b", "t"), "");
    }

    #[test]
    fn formula_preview_counts_characters_not_bytes() {
        let accented = "č".repeat(64);
        assert_eq!(formula_preview(&accented, "t"), accented);
        assert_eq!(formula_preview(&"č".repeat(65), "t"), "");
    }

    #[test]
    fn preview_equation_fits_a_written_equation_on_one_line() {
        assert_eq!(preview_equation("  Cena ×\tMnozstvo  "), "Cena × Mnozstvo");
        assert_eq!(
            preview_equation("if Mnozstvo = 0\n  then 0\n  else Hodnota / Mnozstvo"),
            "if Mnozstvo = 0 then 0 else Hodnota / Mnozstvo"
        );
        assert_eq!(preview_equation("x = a × 2\nx + 1"), "x = a × 2; x + 1");
        assert_eq!(preview_equation(&"č".repeat(64)), "č".repeat(64));
        assert_eq!(preview_equation(&"č".repeat(65)), "");
        assert_eq!(preview_equation(" \n "), "");
    }

    #[test]
    fn suggested_equation_is_readable_math_or_nothing() {
        let line_total = r#"(decimal-mul (steel_get_column "Tovar" "Cena") (steel_get_column "Tovar" "Mnozstvo"))"#;
        assert_eq!(suggested_equation(line_total, "Tovar"), "Cena × Mnozstvo");
        assert_eq!(
            suggested_equation("(let ((x (* a 2))) (+ x 1))", "t"),
            "x = a × 2\nx + 1"
        );
        assert_eq!(
            preview_equation(&suggested_equation("(let ((x (* a 2))) (+ x 1))", "t")),
            formula_preview("(let ((x (* a 2))) (+ x 1))", "t")
        );
        assert_eq!(suggested_equation("(custom-fn (* a b) 2)", "t"), "");
        assert_eq!(suggested_equation("(+ a b", "t"), "");
    }

    #[test]
    fn money_and_decimal_forms_render_as_readable_math() {
        assert_eq!(
            suggested_equation("(decimal-round (* a b) 2)", "t"),
            "round(a × b, 2)"
        );
        assert_eq!(readable_formula("(decimal-min a b)", "t"), "min(a, b)");
        assert_eq!(readable_formula("(decimal-max a b c)", "t"), "max(a, b, c)");
        assert_eq!(readable_formula("(decimal-sqrt (+ a b))", "t"), "sqrt(a + b)");
        assert_eq!(readable_formula("(decimal-pow (+ a b) 2)", "t"), "(a + b) ^ 2");
        assert_eq!(readable_formula("(* a (decimal-pow b 2))", "t"), "a × b ^ 2");
        let with_vat = r#"(money-mul (steel_get_column "invoice" "price") (decimal-add 1 (decimal "0.23")))"#;
        assert_eq!(suggested_equation(with_vat, "invoice"), "price × (1 + 0.23)");
        assert_eq!(formula_preview(with_vat, "invoice"), "price × (1 + 0.23)");

        let average = r#"(if (decimal-eq (steel_get_column "card" "qty") 0) (money-new "EUR" 0) (money-div (steel_get_column "card" "value") (steel_get_column "card" "qty")))"#;
        assert_eq!(
            suggested_equation(average, "card"),
            "if qty = 0 then 0 EUR else value / qty"
        );

        assert_eq!(
            readable_formula(r#"(money-new "EUR" (decimal-add 1 2))"#, "t"),
            "(1 + 2) EUR"
        );
        assert_eq!(
            readable_formula(r#"(money-new "EUR" (decimal-neg x))"#, "t"),
            "-x EUR"
        );
        assert_eq!(
            readable_formula(
                r#"(decimal-add (money-amount (steel_get_column "invoice" "price") "EUR") (decimal "2.5"))"#,
                "invoice"
            ),
            "price + 2.5"
        );
        assert_eq!(
            readable_formula(r#"(money-abs (money-sub a b))"#, "t"),
            "abs(a - b)"
        );
        assert_eq!(
            readable_formula(r#"(and (money-gte a b) (money-lte c d))"#, "t"),
            "a ≥ b and c ≤ d"
        );
    }

    #[test]
    fn script_ledger_effects_extracts_all_ledger_calls() {
        let script = r#"(if (>= qty 0) (quantity-add "Karta" "Hodnota" qty) (quantity-subtract "Karta" "Hodnota" (abs qty)))"#;
        assert_eq!(
            script_ledger_effects(script, "Prijem"),
            vec![
                ScriptLedgerEffectRef {
                    operation: LedgerEffectOperation::Add,
                    link_column: "Karta".to_string(),
                    target_column: "Hodnota".to_string(),
                },
                ScriptLedgerEffectRef {
                    operation: LedgerEffectOperation::Subtract,
                    link_column: "Karta".to_string(),
                    target_column: "Hodnota".to_string(),
                },
            ]
        );
        assert_eq!(
            script_ledger_effects(r#"@add(Karta.Pocet_MJ 1)"#, "Prijem"),
            vec![ScriptLedgerEffectRef {
                operation: LedgerEffectOperation::Add,
                link_column: "Karta".to_string(),
                target_column: "Pocet_MJ".to_string(),
            }]
        );
        assert_eq!(
            script_ledger_effects(
                r#"(begin (boolean-contribute "Order" "Paid" #true) (enum-push "Order" "Status" "done" "2026-01-01"))"#,
                "Payments"
            ),
            vec![
                ScriptLedgerEffectRef {
                    operation: LedgerEffectOperation::Boolean,
                    link_column: "Order".to_string(),
                    target_column: "Paid".to_string(),
                },
                ScriptLedgerEffectRef {
                    operation: LedgerEffectOperation::Enum,
                    link_column: "Order".to_string(),
                    target_column: "Status".to_string(),
                },
            ]
        );
    }

    #[test]
    fn readable_formula_distinguishes_own_and_linked_columns_sharing_table_name() {
        let script = r#"(decimal-add (steel_get_own_column "Cena") (steel_get_linked_column "Tovar" "Cena"))"#;
        assert_eq!(readable_formula(script, "Tovar"), "Cena + Tovar.Cena");
        assert_eq!(suggested_equation(script, "Tovar"), "Cena + Tovar.Cena");
        assert_eq!(formula_preview(script, "Tovar"), "Cena + Tovar.Cena");
    }
}
