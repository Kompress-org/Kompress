mod tests {
    use super::*;
    use crate::proto::kompress::common::{CellValue, cell_value::Kind};

    fn context(
        column_values: HashMap<(String, String), ScriptValue>,
        aggregate_values: HashMap<(AggregateOperation, String, String, String), ScriptValue>,
        present_variables: &[&str],
        target_money_currency: Option<&str>,
    ) -> ClientSteelContext {
        ClientSteelContext::new(
            column_values,
            aggregate_values,
            present_variables
                .iter()
                .map(|value| (*value).to_string())
                .collect(),
            if target_money_currency.is_some() { FieldType::Money } else { FieldType::Text },
            target_money_currency.map(str::to_string),
        )
    }

    #[test]
    fn expands_same_table_reference_shorthand() {
        assert_eq!(
            expand_script_reference_shorthand("(+ @amount @tax)"),
            r#"(+ (steel_get_column "amount") (steel_get_column "tax"))"#
        );
    }

    #[test]
    fn expands_cross_table_reference_shorthand() {
        assert_eq!(
            expand_script_reference_shorthand("(+ @invoice.amount @department.bonus)"),
            r#"(+ (steel_get_column "invoice" "amount") (steel_get_column "department" "bonus"))"#
        );
    }

    #[test]
    fn expands_related_aggregate_shorthand() {
        assert_eq!(
            expand_script_reference_shorthand(
                "(+ @sum(c.amount via m) @count_distinct(c.code via m))",
            ),
            r#"(+ (steel_related_aggregate "sum" "c" "amount" "m") (steel_related_aggregate "count_distinct" "c" "code" "m"))"#
        );
        assert_eq!(
            expand_script_reference_shorthand("(if @exists(c via m) @count_rows(c via m) 0)"),
            r#"(if (steel_related_exists "c" "m") (steel_related_count_rows "c" "m") 0)"#
        );
        assert_eq!(
            expand_script_reference_shorthand("@sum(c.amount)"),
            "@sum(c.amount)"
        );
    }

    #[test]
    fn expands_quantity_ledger_effect_shorthand() {
        assert_eq!(
            expand_script_reference_shorthand("@add(product.stock @quantity)"),
            r#"(quantity-add "product" "stock" (steel_get_column "quantity"))"#
        );
        assert_eq!(
            expand_script_reference_shorthand("@sub(product.stock 5)"),
            r#"(quantity-subtract "product" "stock" 5)"#
        );
    }

    #[test]
    fn does_not_expand_aggregate_text_inside_strings() {
        assert_eq!(
            expand_script_reference_shorthand(r#""@sum(c.amount)""#),
            r#""@sum(c.amount)""#
        );
    }

    #[test]
    fn executes_related_aggregate_from_prepared_context() {
        let result = execute_client_script_typed(
            "(decimal-add @sum(d.amount via m) @fee)",
            "b",
            context(
                HashMap::new(),
                HashMap::from([(
                    (
                        AggregateOperation::Sum,
                        "d".to_string(),
                        "amount".to_string(),
                        "m".to_string(),
                    ),
                    ScriptValue::Decimal(rust_decimal::Decimal::from(6)),
                )]),
                &["fee"],
                None,
            )
            .with_own_column_values(HashMap::from([(
                "fee".to_string(),
                ScriptValue::Decimal(rust_decimal::Decimal::from(4)),
            )])),
        );

        assert_eq!(
            result.expect("script should execute").as_deref(),
            Some("10")
        );
    }

    #[test]
    fn preserves_empty_aggregate_as_no_value() {
        let result = execute_client_script_typed(
            "@sum(d.amount via m)",
            "b",
            context(
                HashMap::new(),
                HashMap::from([(
                    (
                        AggregateOperation::Sum,
                        "d".to_string(),
                        "amount".to_string(),
                        "m".to_string(),
                    ),
                    ScriptValue::Empty,
                )]),
                &[],
                None,
            ),
        );

        assert_eq!(result.expect("script should execute").as_deref(), Some(""));
    }

    #[test]
    fn row_values_are_not_exposed_as_bare_bindings() {
        let result = execute_client_script_typed(
            "foo",
            "invoice",
            context(HashMap::new(), HashMap::new(), &["foo"], None),
        );

        assert!(result.is_err());
    }

    #[test]
    fn script_global_definitions_are_rejected() {
        let result = execute_client_script_typed(
            r#"(begin (define leaked "x") leaked)"#,
            "invoice",
            ClientSteelContext::default(),
        );

        assert!(result.is_err());
    }

    #[test]
    fn money_uses_explicit_operations_and_preserves_currency() {
        let price = ScriptValue::Money(crate::iso_money::money_from_strings("EUR", "10").unwrap());
        let result = execute_client_script_typed(
            r#"(money-mul (steel_get_column "invoice" "price") (decimal-add 1 (decimal "1.5")))"#,
            "invoice",
            context(
                HashMap::from([(("invoice".to_string(), "price".to_string()), price)]),
                HashMap::new(),
                &["price"],
                Some("EUR"),
            ),
        )
        .expect("money script should execute");

        assert_eq!(result.as_deref(), Some("25.00"));
    }

    #[test]
    fn decimal_arithmetic_cannot_consume_money() {
        let price = ScriptValue::Money(crate::iso_money::money_from_strings("EUR", "10").unwrap());
        let result = execute_client_script_typed(
            r#"(decimal-add (steel_get_column "invoice" "price") 1)"#,
            "invoice",
            context(
                HashMap::from([(("invoice".to_string(), "price".to_string()), price)]),
                HashMap::new(),
                &["price"],
                Some("EUR"),
            ),
        );

        assert!(result.is_err());
    }

    #[test]
    fn money_amount_can_feed_decimal_arithmetic() {
        let price = ScriptValue::Money(crate::iso_money::money_from_strings("EUR", "10").unwrap());
        let result = execute_client_script_typed(
            r#"(decimal-add (money-amount (steel_get_column "invoice" "price") "EUR") (decimal "2.5"))"#,
            "invoice",
            context(
                HashMap::from([(("invoice".to_string(), "price".to_string()), price)]),
                HashMap::new(),
                &["price"],
                None,
            ),
        )
        .expect("money amount should feed decimal arithmetic");

        assert_eq!(result.as_deref(), Some("12.5"));
    }

    #[test]
    fn money_amount_rejects_unexpected_currency() {
        let price = ScriptValue::Money(crate::iso_money::money_from_strings("EUR", "10").unwrap());
        let result = execute_client_script_typed(
            r#"(money-amount (steel_get_column "invoice" "price") "USD")"#,
            "invoice",
            context(
                HashMap::from([(("invoice".to_string(), "price".to_string()), price)]),
                HashMap::new(),
                &["price"],
                None,
            ),
        );

        assert!(result.is_err());
    }

    #[test]
    fn boolean_inputs_drive_conditionals_and_ledger_previews_as_native_booleans() {
        for (input, expected) in [(false, "false"), (true, "true")] {
            let result = execute_client_script_typed(
                r#"(boolean-contribute "product" "available" (steel_get_column "invoice" "enabled"))"#,
                "invoice",
                context(
                    HashMap::from([(
                        ("invoice".to_string(), "enabled".to_string()),
                        ScriptValue::Boolean(input),
                    )]),
                    HashMap::new(),
                    &["enabled"],
                    None,
                ),
            ).unwrap();
            assert_eq!(result.as_deref(), Some(expected));
        }
        let result = execute_client_script_typed(
            r#"(if (steel_get_column "invoice" "enabled") "yes" "no")"#,
            "invoice",
            context(
                HashMap::from([(
                    ("invoice".to_string(), "enabled".to_string()),
                    ScriptValue::Boolean(false),
                )]),
                HashMap::new(),
                &["enabled"],
                None,
            ),
        )
        .unwrap();
        assert_eq!(result.as_deref(), Some("no"));
    }

    #[test]
    fn scripts_run_as_written_with_exact_arithmetic() {
        let result = execute_client_script_typed(
            r#"(if (string=? "(+ 1 2)" "(+ 1 2)") (decimal-add (decimal "0.1") (decimal "0.2")) 0)"#,
            "invoice",
            ClientSteelContext::default(),
        )
        .unwrap();
        assert_eq!(result.as_deref(), Some("0.3"));
        assert!(execute_client_script_typed("(decimal-add 1", "invoice", ClientSteelContext::default()).is_err());
        assert!(execute_client_script_typed("(+ 1 2)", "invoice", ClientSteelContext::default()).is_err());
        assert!(execute_client_script_typed("(decimal-add 0.1 1)", "invoice", ClientSteelContext::default()).is_err());
        assert_eq!(
            execute_client_script_typed(
                r#""  literal text  ""#,
                "invoice",
                ClientSteelContext::default(),
            )
            .unwrap()
            .as_deref(),
            Some("  literal text  ")
        );
    }

    #[test]
    fn money_intermediates_keep_decimal_precision_until_target_rounding() {
        let result = execute_client_script_typed(
            r#"(money-mul (money-div (money-new "EUR" 10) 3) 3)"#,
            "invoice",
            context(HashMap::new(), HashMap::new(), &[], Some("EUR")),
        )
        .unwrap();
        assert_eq!(result.as_deref(), Some("10.00"));

        let script = r#"(money-div (money-new "EUR" (decimal "0.03")) (decimal "2.0000000000000000000000000001"))"#;
        assert_eq!(
            execute_client_script_typed(
                script,
                "invoice",
                context(HashMap::new(), HashMap::new(), &[], Some("EUR")),
            ).unwrap().as_deref(),
            Some("0.015")
        );
        let result = execute_client_script_typed(
            script,
            "invoice",
            context(HashMap::new(), HashMap::new(), &[], Some("EUR"))
                .with_money_rounding(MoneyRounding::HalfUp),
        )
        .unwrap();
        assert_eq!(result.as_deref(), Some("0.02"));
    }

    #[test]
    fn sandbox_rejects_macro_mutation_without_poisoning_following_runs() {
        assert!(
            execute_client_script_typed(
                "(struct money-mul (a))",
                "invoice",
                ClientSteelContext::default(),
            )
            .is_err()
        );
        assert_eq!(
            execute_client_script_typed("(decimal-add 1 2)", "invoice", ClientSteelContext::default(),)
                .unwrap()
                .as_deref(),
            Some("3")
        );
    }

    #[test]
    fn temporal_inputs_are_available_as_canonical_strings() {
        assert!(!is_prohibited_type(&FieldType::Date));
        assert!(!is_prohibited_type(&FieldType::Instant(Default::default())));
        assert!(is_prohibited_type(&FieldType::BigInt));
        let result = execute_client_script_typed(
            r#"(string-append "Due: " (steel_get_column "invoice" "due"))"#,
            "invoice",
            context(
                HashMap::from([(
                    ("invoice".to_string(), "due".to_string()),
                    ScriptValue::Text("2026-10-15".to_string()),
                )]),
                HashMap::new(),
                &["due"],
                None,
            ),
        )
        .unwrap();
        assert_eq!(result.as_deref(), Some("Due: 2026-10-15"));
    }

    #[test]
    fn quantity_preview_rejects_nonpositive_amounts() {
        assert_eq!(
            execute_client_script_typed(
                r#"(quantity-add "product" "stock" 5)"#,
                "invoice",
                ClientSteelContext::default(),
            )
            .unwrap()
            .as_deref(),
            Some("5")
        );
        for amount in ["0", "-1"] {
            assert!(
                execute_client_script_typed(
                    &format!("(quantity-add \"product\" \"stock\" {amount})"),
                    "invoice",
                    ClientSteelContext::default(),
                )
                .is_err()
            );
        }
    }
    #[test]
    fn decimal_values_are_distinct_from_text_and_booleans() {
        // Decimal text is no number: a script writes (decimal "10").
        for script in ["(decimal-add #t 1)", r#"(money-new "EUR" "10")"#, r#"(money-mul (money-new "EUR" 1) "2")"#] {
            assert!(execute_client_script_typed(script, "invoice", ClientSteelContext::default()).is_err(), "{script}");
        }
        for value in [Kind::Integer(2), Kind::Decimal("2".into())] {
            let value = ScriptValue::from_cell(&CellValue { kind: Some(value) }, None).unwrap();
            assert!(matches!(value, ScriptValue::Decimal(_)));
            let result = execute_client_script_typed(
                r#"(decimal-add @amount (decimal "1.50"))"#,
                "invoice",
                context(HashMap::new(), HashMap::new(), &[], None)
                    .with_own_column_values(HashMap::from([("amount".to_string(), value)])),
            ).unwrap();
            assert_eq!(result.as_deref(), Some("3.50"));
        }
        let text = |value: &str| CellValue { kind: Some(Kind::Text(value.into())) };
        assert!(matches!(ScriptValue::from_cell(&text("2"), None).unwrap(), ScriptValue::Text(_)));
        assert!(matches!(ScriptValue::from_cell(&text(""), None).unwrap(), ScriptValue::Empty));
    }

    #[test]
    fn decimal_results_and_money_construction_use_canonical_text() {
        for (script, currency, expected) in [
            (r#"(decimal-add (decimal "1.50") 2)"#, None, "3.50"),
            (r#""1.50""#, None, "1.50"),
            (r#"(money-new "EUR" (decimal-add (decimal "1.50") 2))"#, Some("EUR"), "3.50"),
            ("(begin (set-precision 2) (decimal-div 10 3))", None, "3.33"),
            (r#"(decimal-round (decimal "1.234") 2)"#, None, "1.23"),
            (r#"(decimal-format (decimal "1.234") 2)"#, None, "1.23"),
            (r#"(decimal? (decimal "2.5"))"#, None, "true"),
            ("(decimal? 2)", None, "false"),
            (r#"(decimal? "2")"#, None, "false"),
        ] {
            let result = execute_client_script_typed(
                script, "invoice", context(HashMap::new(), HashMap::new(), &[], currency),
            ).unwrap();
            assert_eq!(result.as_deref(), Some(expected), "{script}");
        }
    }

    #[test]
    fn money_cells_keep_their_currency() {
        let money = CellValue {
            kind: Some(Kind::Money(crate::proto::kompress::common::Money {
                amount: "10.50".into(),
                currency: "EUR".into(),
            })),
        };
        let ScriptValue::Money(value) = ScriptValue::from_cell(&money, None).unwrap() else {
            panic!("money expected");
        };
        assert_eq!(crate::iso_money::money_text(&value), "10.50");
        assert_eq!(value.currency().iso_alpha_code, "EUR");
        assert!(ScriptValue::from_cell(&CellValue { kind: None }, None).is_err());
    }

    /// The preview reads a result as the server does: as a value of the
    /// target column, so a copied link is a link and a boolean is not one.
    #[test]
    fn results_are_read_as_values_of_their_target_column() {
        let run = |target: FieldType, script: &str| {
            execute_client_script_typed(
                script,
                "orders",
                ClientSteelContext::new(
                    HashMap::from([(
                        ("orders".to_string(), "source_customer".to_string()),
                        ScriptValue::Text("7".into()),
                    )]),
                    HashMap::new(),
                    HashSet::new(),
                    target,
                    None,
                ),
            )
        };
        let link = || FieldType::Link("customers".into());
        assert_eq!(
            run(link(), r#"(steel_get_column "orders" "source_customer")"#).unwrap().as_deref(),
            Some("7")
        );
        assert_eq!(run(link(), "(decimal-add 6 1)").unwrap().as_deref(), Some("7"));
        assert!(run(link(), "#t").is_err());
        assert_eq!(run(FieldType::Int, r#"(decimal-mul (decimal "2.50") 2)"#).unwrap().as_deref(), Some("5"));
        assert!(run(FieldType::Int, r#""5""#).is_err());
        assert!(run(FieldType::Boolean, "1").is_err());
    }

    #[test]
    fn precision_set_by_one_script_does_not_reach_the_next() {
        let run = |script| {
            execute_client_script_typed(script, "invoice", ClientSteelContext::default()).unwrap()
        };
        assert_eq!(run("(begin (set-precision 2) (decimal-div 10 3))").as_deref(), Some("3.33"));
        assert_ne!(run("(decimal-div 10 3)").as_deref(), Some("3.33"));
    }

    #[test]
    fn derived_presence_skips_script_even_when_empty_read_is_in_unused_branch() {
        let context = context(
            HashMap::from([(("orders".into(), "amount".into()), ScriptValue::Empty)]),
            HashMap::new(), &[], None,
        );
        assert_eq!(execute_client_script_typed(
            r#"(if #false (steel_get_column "orders" "amount") (quantity-add "stock" "quantity" -1))"#,
            "orders", context,
        ).unwrap(), Some(String::new()));
    }

    #[test]
    fn guarded_vat_rate_only_requires_a_value_when_read_unconditionally() {
        let script = r#"(if (has-var? "rate") (money-mul @base (decimal-div @rate 100))
                         (if (equal? @category "O") (money-mul @base 0) void))"#;
        for (category, rate, expected) in [("O", "", "0.00"), ("S", "", ""), ("S", "23", "4.60")] {
            let present = if rate.is_empty() { &["base", "category"][..] } else { &["base", "category", "rate"][..] };
            let inputs = context(HashMap::new(), HashMap::new(), present, Some("EUR"))
                .with_own_column_values(HashMap::from([
                    ("base".into(), ScriptValue::from_input("20", &FieldType::Money, Some("EUR")).unwrap()),
                    ("category".into(), ScriptValue::Text(category.into())),
                    ("rate".into(), ScriptValue::from_input(rate, &FieldType::Numeric, None).unwrap()),
                ]));
            let guarded = inputs.clone().with_presence_only_columns(HashSet::from(["rate".into()]));
            assert_eq!(execute_client_script_typed(script, "vat", guarded).unwrap().as_deref(), Some(expected));
            if rate.is_empty() {
                assert_eq!(execute_client_script_typed(script, "vat", inputs).unwrap().as_deref(), Some(""));
            }
        }
    }

    #[test]
    fn derived_presence_excludes_target_and_aggregates_and_keeps_false_and_zero() {
        let context = context(
            HashMap::new(),
            HashMap::from([((AggregateOperation::Min, "items".into(), "amount".into(), "orders".into()), ScriptValue::Empty)]),
            &[], None,
        )
        .with_own_column_values(HashMap::from([
            ("target".into(), ScriptValue::Empty),
            ("amount".into(), ScriptValue::Decimal(0.into())),
            ("flag".into(), ScriptValue::Boolean(false)),
        ]))
        .with_target_column("orders", "target");
        assert_eq!(execute_client_script_typed(r#""ran""#, "orders", context).unwrap(), Some("ran".into()));
    }
    #[test]
    fn derived_presence_empty_money_result_stays_empty() {
        assert_eq!(process_string_results(
            vec![SteelVal::Void], Some("EUR"), MoneyRounding::None,
            Some(&(FieldType::Money, Some("EUR".into()))),
        ).unwrap(), vec![String::new()]);
    }

    #[test]
    fn own_and_linked_columns_stay_separate_when_link_shares_table_name() {
        let ctx = context(
            HashMap::from([(
                ("Tovar".to_string(), "Kod".to_string()),
                ScriptValue::Text("OSN-1".to_string()),
            )]),
            HashMap::new(),
            &["Kod"],
            None,
        )
        .with_own_column_values(HashMap::from([(
            "Kod".to_string(),
            ScriptValue::Text("TOV-1".to_string()),
        )]));

        let result = execute_client_script_typed(
            r#"(string-append (steel_get_column "Kod") "|" (steel_get_column "Tovar" "Kod"))"#,
            "Tovar",
            ctx,
        )
        .expect("own and linked reads should not shadow each other");
        assert_eq!(result.as_deref(), Some("TOV-1|OSN-1"));

        // An undeclared own column must not fall back to a link carrying the table's name.
        let linked_only = context(
            HashMap::from([(
                ("Tovar".to_string(), "Kod".to_string()),
                ScriptValue::Text("OSN-1".to_string()),
            )]),
            HashMap::new(),
            &[],
            None,
        )
        .with_own_column_values(HashMap::new());
        let error = execute_client_script_typed(
            r#"(steel_get_column "Kod")"#,
            "Tovar",
            linked_only,
        )
        .expect_err("undeclared own column must not read a shadowing link");
        assert!(error.contains("undeclared column"));

        // An undeclared linked column carrying the table's own name must not
        // fall back to an own-row column of the same name.
        let own_only = context(HashMap::new(), HashMap::new(), &["Kod"], None)
            .with_own_column_values(HashMap::from([(
                "Kod".to_string(),
                ScriptValue::Text("TOV-1".to_string()),
            )]));
        let error = execute_client_script_typed(
            r#"(steel_get_column "Tovar" "Kod")"#,
            "Tovar",
            own_only,
        )
        .expect_err("2-arg steel_get_column must not fall back to own-row columns");
        assert!(error.contains("undeclared column"));
    }

}
