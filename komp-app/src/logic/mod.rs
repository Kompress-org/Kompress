//! Steel reference shorthand and completion rules shared by the frontends.

mod references;
pub use references::{ReferenceContext, SuggestionItem, SuggestionQuery};

pub fn expand_script_reference_shorthand(script: &str, current_table: &str) -> String {
    let chars = script.chars().collect::<Vec<_>>();
    let mut output = String::with_capacity(script.len());
    let mut idx = 0;
    let mut in_string = false;
    let mut escaped = false;

    while idx < chars.len() {
        let ch = chars[idx];

        if in_string {
            output.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            idx += 1;
            continue;
        }

        if ch == '"' {
            in_string = true;
            output.push(ch);
            idx += 1;
            continue;
        }

        if ch != '@' {
            output.push(ch);
            idx += 1;
            continue;
        }

        if chars
            .get(idx + 1)
            .is_some_and(|next| !next.is_alphanumeric() && *next != '_')
        {
            output.push(ch);
            idx += 1;
            continue;
        }

        let prev = idx.checked_sub(1).and_then(|pos| chars.get(pos)).copied();
        if prev.is_some_and(|prev| prev.is_alphanumeric() || prev == '_' || prev == '.') {
            output.push(ch);
            idx += 1;
            continue;
        }

        let start = idx + 1;
        let mut end = start;
        while end < chars.len() && (chars[end].is_alphanumeric() || chars[end] == '_') {
            end += 1;
        }

        if end == start {
            output.push(ch);
            idx += 1;
            continue;
        }

        let first = chars[start..end].iter().collect::<String>();
        if first == "sql" {
            output.push('@');
            idx += 1;
            continue;
        }

        if end < chars.len() && chars[end] == '(' {
            let argument_start = end + 1;
            let mut closing = argument_start;
            let mut depth = 1_usize;
            let mut argument_in_string = false;
            let mut argument_escaped = false;
            while closing < chars.len() {
                let argument_ch = chars[closing];
                if argument_in_string {
                    if argument_escaped {
                        argument_escaped = false;
                    } else if argument_ch == '\\' {
                        argument_escaped = true;
                    } else if argument_ch == '"' {
                        argument_in_string = false;
                    }
                } else if argument_ch == '"' {
                    argument_in_string = true;
                } else if argument_ch == '(' {
                    depth += 1;
                } else if argument_ch == ')' {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                closing += 1;
            }
            if closing < chars.len() && depth == 0 {
                let argument = chars[argument_start..closing].iter().collect::<String>();
                if matches!(first.as_str(), "add" | "sub") {
                    if let Some((reference, amount)) = argument.trim().split_once(char::is_whitespace)
                    {
                        if let Some((table, column)) = reference.split_once('.') {
                            let valid_identifier = |value: &str| {
                                !value.is_empty()
                                    && value.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
                            };
                            if valid_identifier(table)
                                && valid_identifier(column)
                                && !amount.trim().is_empty()
                            {
                                let function = if first == "add" {
                                    "quantity-add"
                                } else {
                                    "quantity-subtract"
                                };
                                let expanded_amount =
                                    expand_script_reference_shorthand(amount.trim(), current_table);
                                output.push_str(&format!(
                                    r#"({function} "{table}" "{column}" {expanded_amount})"#
                                ));
                                idx = closing + 1;
                                continue;
                            }
                        }
                    }
                }
                let parts = argument.split_whitespace().collect::<Vec<_>>();
                let [reference, "via", anchor] = parts.as_slice() else {
                    output.push(ch);
                    idx += 1;
                    continue;
                };
                let reference = *reference;
                let anchor = *anchor;
                let valid_identifier = |value: &str| {
                    !value.is_empty() && value.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
                };
                if valid_identifier(anchor) {
                    match first.as_str() {
                        "count_rows" | "exists" if valid_identifier(reference) => {
                            let function = if first == "count_rows" {
                                "steel_related_count_rows"
                            } else {
                                "steel_related_exists"
                            };
                            output.push_str(&format!(r#"({function} "{reference}" "{anchor}")"#));
                            idx = closing + 1;
                            continue;
                        }
                        "sum" | "min" | "max" | "count" | "count_distinct" | "any" | "all" => {
                            if let Some((table, column)) = reference.split_once('.') {
                                if valid_identifier(table) && valid_identifier(column) {
                                    output.push_str(&format!(
                                        r#"(steel_related_aggregate "{}" "{}" "{}" "{}")"#,
                                        first, table, column, anchor
                                    ));
                                    idx = closing + 1;
                                    continue;
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        let cursor = end;

        if cursor < chars.len() && chars[cursor] == '.' {
            let second_start = cursor + 1;
            let mut second_end = second_start;
            while second_end < chars.len()
                && (chars[second_end].is_alphanumeric() || chars[second_end] == '_')
            {
                second_end += 1;
            }

            if second_end > second_start {
                let column = chars[second_start..second_end].iter().collect::<String>();
                output.push_str(&format!(r#"(steel_get_column "{}" "{}")"#, first, column));
                idx = second_end;
                continue;
            }
        }

        output.push_str(&format!(
            r#"(steel_get_column "{}" "{}")"#,
            current_table, first
        ));
        idx = cursor;
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expands_same_table_reference_shorthand() {
        assert_eq!(
            expand_script_reference_shorthand("(+ @amount @tax)", "invoice"),
            r#"(+ (steel_get_column "invoice" "amount") (steel_get_column "invoice" "tax"))"#
        );
    }

    #[test]
    fn expands_cross_table_reference_shorthand() {
        assert_eq!(
            expand_script_reference_shorthand("(+ @invoice.amount @department.bonus)", "invoice"),
            r#"(+ (steel_get_column "invoice" "amount") (steel_get_column "department" "bonus"))"#
        );
    }

    #[test]
    fn expands_related_aggregate_shorthand() {
        assert_eq!(
            expand_script_reference_shorthand(
                "(+ @sum(c.amount via m) @count_distinct(c.code via m))",
                "b",
            ),
            r#"(+ (steel_related_aggregate "sum" "c" "amount" "m") (steel_related_aggregate "count_distinct" "c" "code" "m"))"#
        );
        assert_eq!(
            expand_script_reference_shorthand("(if @exists(c via m) @count_rows(c via m) 0)", "b"),
            r#"(if (steel_related_exists "c" "m") (steel_related_count_rows "c" "m") 0)"#
        );
        assert_eq!(
            expand_script_reference_shorthand("@sum(c.amount)", "b"),
            "@sum(c.amount)"
        );
    }

    #[test]
    fn expands_quantity_ledger_effect_shorthand() {
        assert_eq!(
            expand_script_reference_shorthand(
                "@add(product.stock @quantity)",
                "delivery"
            ),
            r#"(quantity-add "product" "stock" (steel_get_column "delivery" "quantity"))"#
        );
        assert_eq!(
            expand_script_reference_shorthand("@sub(product.stock 5)", "delivery"),
            r#"(quantity-subtract "product" "stock" 5)"#
        );
    }

    #[test]
    fn does_not_expand_aggregate_text_inside_strings() {
        assert_eq!(
            expand_script_reference_shorthand(r#""@sum(c.amount)""#, "b"),
            r#""@sum(c.amount)""#
        );
    }

}
