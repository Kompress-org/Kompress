use super::*;
use common::proto::kompress::table_definition::{ColumnDefinition, TableDetail};
use common::proto::kompress::common::CurrencyFill;
use common::proto::kompress::table_script::{
    HydrateScriptDependenciesResponse, HydratedAggregateValue, HydratedColumnValue,
    ScriptDependencyKind as ProtoKind,
};

fn column(name: &str, field_type: &str) -> ColumnDefinition {
    ColumnDefinition {
        name: name.into(),
        field_type: field_type.into(),
        ..Default::default()
    }
}

fn dependency(table: &str, name: &str, link: &str, column: &str) -> PbScriptDependency {
    PbScriptDependency {
        target_table: table.into(),
        name_in_script: name.into(),
        link_column: link.into(),
        column: column.into(),
        dependency_type: ProtoKind::ColumnAccess.into(),
        ..Default::default()
    }
}

fn script(
    target: &str,
    field_type: &str,
    source: &str,
    dependencies: Vec<PbScriptDependency>,
) -> StoredTableScript {
    StoredTableScript {
        id: 1,
        target_column: target.into(),
        target_column_type: field_type.into(),
        script: source.into(),
        dependencies,
        ..Default::default()
    }
}

fn snapshot(
    columns: Vec<ColumnDefinition>,
    scripts: Vec<StoredTableScript>,
) -> ScriptPreviewSnapshot {
    ScriptPreviewSnapshot {
        table_name: "invoice".into(),
        scripts: GetTableScriptsResponse { scripts },
        tables: vec![TableDetail {
            name: "invoice".into(),
            columns,
            ..Default::default()
        }],
        dependencies: HydrateScriptDependenciesResponse::default(),
        source_currencies: HashMap::new(),
        row_data: HashMap::new(),
    }
}

#[test]
fn guarded_vat_rate_preview_distinguishes_empty_from_filled_inputs() {
    let money = |name| ColumnDefinition { currency: "EUR".into(), ..column(name, "money") };
    let mut rate = dependency("invoice", "invoice", "", "VAT rate");
    rate.presence_only = true;
    let preview = snapshot(
        vec![money("Taxable amount"), money("Tax amount"), column("VAT category", "text"), column("VAT rate", "numeric")],
        vec![script(
            "Tax amount",
            "money",
            r#"(if (has-var? "VAT rate")
                   (money-mul (steel_get_column "Taxable amount") (decimal-div (steel_get_column "VAT rate") 100))
                   (if (equal? (steel_get_column "VAT category") "O") (money-mul (steel_get_column "Taxable amount") 0) void))"#,
            vec![rate, dependency("invoice", "invoice", "", "Taxable amount"), dependency("invoice", "invoice", "", "VAT category")],
        )],
    );
    let row = |category: &str, rate: &str| HashMap::from([
        ("Taxable amount".into(), "20".into()),
        ("VAT category".into(), category.into()),
        ("VAT rate".into(), rate.into()),
    ]);
    for (category, rate, expected) in [("O", "", "0.00"), ("S", "", ""), ("S", "23", "4.60")] {
        let result = evaluate_script_preview(preview.clone(), row(category, rate)).unwrap();
        assert_eq!(result["Tax amount"], expected);
    }
    for position in [0, 1] {
        let mut mixed = preview.clone();
        let script = &mut mixed.scripts.scripts[0];
        script.script = format!(r#"(begin (steel_get_column "VAT rate") {})"#, script.script);
        script.dependencies.insert(position, dependency("invoice", "invoice", "", "VAT rate"));
        assert_eq!(evaluate_script_preview(mixed, row("O", "")).unwrap()["Tax amount"], "");
    }
}

#[test]
fn previews_use_shared_money_rounding_and_native_booleans() {
    let mut total = column("total", "MONEY");
    total.currency = "EUR".into();
    total.rounding = MoneyRounding::HalfUp.into();
    let snapshot = snapshot(
        vec![
            total,
            column("enabled", "BOOLEAN"),
            column("status", "TEXT"),
        ],
        vec![
            script(
                "total",
                "MONEY",
                r#"(money-div (money-new "EUR" (decimal "0.03")) (decimal "2.0000000000000000000000000001"))"#,
                vec![],
            ),
            script(
                "status",
                "TEXT",
                r#"(if @enabled "yes" "no")"#,
                vec![dependency("invoice", "invoice", "", "enabled")],
            ),
        ],
    );
    let result = evaluate_script_preview(
        snapshot,
        HashMap::from([("enabled".into(), "n".into())]),
    )
    .unwrap();
    assert_eq!(result["total"], "0.02");
    assert_eq!(result["status"], "no");
    assert_eq!(result.len(), 2);
}

#[test]
fn chained_targets_recompute_from_unsaved_values_in_any_order() {
    let snapshot = snapshot(
        vec![
            column("amount", "INT"),
            column("subtotal", "INT"),
            column("total", "INT"),
        ],
        vec![
            script(
                "total",
                "INT",
                "(decimal-mul @subtotal 2)",
                vec![dependency("invoice", "invoice", "", "subtotal")],
            ),
            script(
                "subtotal",
                "INT",
                "(decimal-add @amount 1)",
                vec![dependency("invoice", "invoice", "", "amount")],
            ),
        ],
    );
    let result =
        evaluate_script_preview(snapshot, HashMap::from([("amount".into(), "7".into())])).unwrap();
    assert_eq!(result["subtotal"], "8");
    assert_eq!(result["total"], "16");
}

#[test]
fn preview_snapshot_transport_preserves_large_ids_and_link_aliases() {
    let mut snapshot = snapshot(
        vec![column("total", "INT")],
        vec![script(
            "total",
            "INT",
            r#"(decimal-add (steel_get_column "buyer alias" "bonus") (steel_get_column "seller alias" "bonus"))"#,
            vec![
                dependency("customers", "buyer alias", "buyer", "bonus"),
                dependency("customers", "seller alias", "seller", "bonus"),
            ],
        )],
    );
    snapshot.dependencies.columns = [(i64::MAX, "2"), (9, "40")]
        .into_iter()
        .map(|(row_id, value)| HydratedColumnValue {
            target_table: "customers".into(),
            row_id,
            column: "bonus".into(),
            value: Some(common::proto::kompress::common::CellValue { kind: Some(common::proto::kompress::common::cell_value::Kind::Integer(value.parse().unwrap())) }),
            field_type: "INT".into(),
        })
        .collect();
    // The Tauri bridge carries this JSON as a string, so JavaScript never parses IDs as f64.
    let encoded = serde_json::to_string(&snapshot).unwrap();
    let snapshot: ScriptPreviewSnapshot = serde_json::from_str(&encoded).unwrap();
    assert_eq!(snapshot.dependencies.columns[0].row_id, i64::MAX);
    let result = evaluate_script_preview(
        snapshot,
        HashMap::from([
            ("buyer".into(), i64::MAX.to_string()),
            ("seller".into(), "9".into()),
        ]),
    )
    .unwrap();
    assert_eq!(result["total"], "42");
}

#[test]
fn failed_previews_publish_no_partial_targets() {
    let snapshot = snapshot(
        vec![column("first", "INT"), column("second", "TEXT")],
        vec![
            script("first", "INT", "(decimal-add 1 2)", vec![]),
            script(
                "second",
                "TEXT",
                r#"(steel_get_column "customers" "secret")"#,
                vec![],
            ),
        ],
    );
    let error = evaluate_script_preview(snapshot, HashMap::new()).unwrap_err();
    assert!(error.to_string().contains("undeclared column"));
}

#[test]
fn preview_cycles_that_keep_changing_are_rejected() {
    let snapshot = snapshot(
        vec![column("first", "INT"), column("second", "INT")],
        vec![
            script(
                "first",
                "INT",
                "(decimal-add @second 1)",
                vec![dependency("invoice", "invoice", "", "second")],
            ),
            script(
                "second",
                "INT",
                "(decimal-add @first 1)",
                vec![dependency("invoice", "invoice", "", "first")],
            ),
        ],
    );
    let error = evaluate_script_preview(
        snapshot,
        HashMap::from([("first".into(), "0".into()), ("second".into(), "0".into())]),
    )
    .unwrap_err();
    assert!(error.to_string().contains("did not converge"));
}

#[test]
fn previews_keep_hidden_inputs_and_overlay_unsaved_edits() {
    let mut snapshot = snapshot(
        vec![
            column("amount", "INT"),
            column("hidden", "INT"),
            column("total", "INT"),
        ],
        vec![script(
            "total",
            "INT",
            "(decimal-add @amount @hidden)",
            vec![
                dependency("invoice", "invoice", "", "amount"),
                dependency("invoice", "invoice", "", "hidden"),
            ],
        )],
    );
    snapshot.row_data =
        HashMap::from([("amount".into(), "7".into()), ("hidden".into(), "2".into())]);
    let result =
        evaluate_script_preview(snapshot, HashMap::from([("amount".into(), "9".into())])).unwrap();
    assert_eq!(result["total"], "11");
}

fn projected_invoice() -> TableDetail {
    TableDetail {
        name: "invoice".into(),
        columns: vec![
            column("product", "LINK(product)"),
            column("customer", "link(customer)"),
            ColumnDefinition {
                linked_value: Some(
                    common::proto::kompress::table_definition::LinkedValueDefinition {
                        link_column: "product".into(),
                        source_column: "price".into(),
                        ..Default::default()
                    },
                ),
                row_currency: None,
                ledger_postings: Vec::new(),
                ..column("price", "INT")
            },
            column("total", "INT"),
        ],
        ..Default::default()
    }
}

#[test]
fn only_links_with_copied_values_are_sources() {
    assert_eq!(linked_value_sources(&projected_invoice()).unwrap(), vec![LinkedValueSource {
        link_column: "product".into(),
        target_table: "product".into(),
        columns: vec![CopiedColumn {
            output: "price".into(),
            source: "price".into(),
            overridable: false,
        }],
    }]);
}

#[test]
fn saves_copy_again_only_for_changed_or_accepted_links() {
    let source = &linked_value_sources(&projected_invoice()).unwrap()[0];
    let stored = HashMap::from([("product".into(), "1".into()), ("price".into(), "5".into())]);
    let from = |product: &str, accepted: bool| {
        let row = HashMap::from([("product".to_string(), product.to_string())]);
        copied_from(source, &stored, &row, accepted)
    };

    assert_eq!(from("1", false), CopiedFrom::StoredRow);
    assert_eq!(from("2", false), CopiedFrom::LinkedRow(2));
    assert_eq!(from("", false), CopiedFrom::Nothing);
    assert_eq!(from("1", true), CopiedFrom::LinkedRow(1));
    assert_eq!(copied_from(source, &HashMap::new(), &HashMap::new(), false), CopiedFrom::StoredRow);
}

fn projection(link: &str, output: &str, input: &str) -> LinkedValueSource {
    LinkedValueSource {
        link_column: link.into(),
        target_table: link.into(),
        columns: vec![CopiedColumn { output: output.into(), source: input.into(), overridable: false }],
    }
}

#[tokio::test]
async fn nested_copies_use_the_new_parents_saved_link_even_when_the_child_id_is_unchanged() {
    use common::proto::kompress::tables_data::{GetTableDataResponse, ResolvedTableLink, ResolvedTableLinkVersion};
    let sources = [
        projection("tax", "copied_rate", "rate"),
        projection("category", "tax", "tax_id"),
        projection("product", "category", "category_id"),
    ];
    for old_id in ["12", "13"] {
        let stored = HashMap::from([
            ("product".into(), "1".into()), ("category".into(), old_id.into()),
            ("copied_rate".into(), "5".into()),
        ]);
        let mut row = stored.clone();
        row.insert("product".into(), "2".into());
        let values = resolve_linked_values(
            &sources, &stored, &row, &ValueWrites::default(),
            async |table: String, id: i64| {
                assert_eq!((table.as_str(), id), ("product", 2), "never fetch a nested generation");
                let mut linked = GetTableDataResponse::default();
                linked.data.insert("category_id".into(), "12".into());
                let tax = ResolvedTableLinkVersion {
                    data: HashMap::from([("rate".into(), "9".into())]),
                    ..Default::default()
                };
                linked.resolved_links.insert("category_id".into(), ResolvedTableLink {
                    id: 12,
                    saved: Some(ResolvedTableLinkVersion {
                        data: HashMap::from([("tax_id".into(), "42".into())]),
                        links: HashMap::from([("tax_id".into(), tax)]),
                        ..Default::default()
                    }),
                    ..Default::default()
                });
                Ok(linked)
            },
        ).await.unwrap();
        assert_eq!(values["category"], "12");
        assert_eq!(values["tax"], "42");
        assert_eq!(values["copied_rate"], "9");
    }
}

#[tokio::test]
async fn restricted_nested_copies_never_fall_back_to_a_live_row() {
    use common::proto::kompress::tables_data::{
        GetTableDataResponse, ResolvedTableLink, ResolvedTableLinkStatus, ResolvedTableLinkVersion,
    };
    let sources = [
        projection("product", "category", "category_id"),
        projection("category", "rate", "rate"),
    ];
    let result = resolve_linked_values(
        &sources, &HashMap::new(), &HashMap::from([("product".into(), "2".into())]), &ValueWrites::default(),
        async |table: String, id: i64| {
            assert_eq!((table.as_str(), id), ("product", 2));
            let mut linked = GetTableDataResponse::default();
            linked.data.insert("category_id".into(), "12".into());
            linked.resolved_links.insert("category_id".into(), ResolvedTableLink {
                id: 12, status: ResolvedTableLinkStatus::Restricted.into(),
                saved: Some(ResolvedTableLinkVersion::default()),
                ..Default::default()
            });
            Ok(linked)
        },
    ).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn deep_preview_continues_only_through_a_live_lookup_at_the_same_revision() {
    use common::proto::kompress::tables_data::{GetTableDataResponse, ResolvedTableLink, ResolvedTableLinkVersion};
    let sources = [
        projection("product", "category", "category_id"),
        projection("category", "tax", "tax_id"),
        projection("tax", "region", "region_id"),
        projection("region", "rate", "rate"),
    ];
    for (live, revision) in [(true, 7), (true, 8), (false, 7)] {
        let result = resolve_linked_values(
            &sources, &HashMap::new(), &HashMap::from([("product".into(), "2".into())]), &ValueWrites::default(),
            async |table: String, id: i64| {
                let mut row = GetTableDataResponse::default();
                let (column, target, saved) = match (table.as_str(), id) {
                    ("product", 2) => {
                        let tax = ResolvedTableLinkVersion {
                            data: HashMap::from([("region_id".into(), "3".into())]),
                            revision: 7, live, ..Default::default()
                        };
                        ("category_id", 12, ResolvedTableLinkVersion {
                            data: HashMap::from([("tax_id".into(), "42".into())]),
                            links: HashMap::from([("tax_id".into(), tax)]),
                            live, ..Default::default()
                        })
                    }
                    ("tax", 42) if live => {
                        row.data.insert("row_revision".into(), revision.to_string());
                        ("region_id", 3, ResolvedTableLinkVersion {
                            data: HashMap::from([("rate".into(), "9".into())]),
                            ..Default::default()
                        })
                    }
                    _ => panic!("unexpected live read of {table} #{id}"),
                };
                row.data.insert(column.into(), target.to_string());
                row.resolved_links.insert(column.into(), ResolvedTableLink {
                    id: target, saved: Some(saved), ..Default::default()
                });
                Ok(row)
            },
        ).await;
        if live && revision == 7 {
            assert_eq!(result.unwrap()["rate"], "9");
        } else {
            assert!(result.is_err());
        }
    }
}

#[test]
fn copied_values_come_from_where_the_server_takes_them() {
    let source = &linked_value_sources(&projected_invoice()).unwrap()[0];
    let stored = HashMap::from([("price".to_string(), "5".to_string())]);
    let linked = HashMap::from([("price".to_string(), "9".to_string())]);
    let price = |from, linked_row: &HashMap<String, String>| {
        copied_values(source, from, &stored, linked_row, &ValueWrites::default())
    };

    assert_eq!(price(CopiedFrom::StoredRow, &linked), vec![("price".into(), "5".into())]);
    assert_eq!(price(CopiedFrom::LinkedRow(2), &linked), vec![("price".into(), "9".into())]);
    assert_eq!(
        price(CopiedFrom::LinkedRow(2), &HashMap::new()),
        vec![("price".into(), "5".into())],
        "a value the linked row omits keeps its stored value"
    );
    assert_eq!(price(CopiedFrom::Nothing, &linked), vec![("price".into(), String::new())]);
}

fn overridable_source() -> LinkedValueSource {
    let mut table = projected_invoice();
    table.columns[2].linked_value.as_mut().unwrap().overridable = true;
    linked_value_sources(&table).unwrap().remove(0)
}

#[test]
fn an_overridable_copied_value_keeps_its_override_across_link_changes_until_reset() {
    let source = overridable_source();
    assert!(source.columns[0].overridable);
    let stored = HashMap::from([("product".to_string(), "1".to_string()), ("price".to_string(), "7".to_string())]);
    let linked = HashMap::from([("price".to_string(), "9".to_string())]);
    let overridden = ValueWrites {
        stored_manual: HashMap::from([("price".to_string(), "5".to_string())]),
        ..Default::default()
    };
    let price = |from, overrides: &ValueWrites| {
        copied_values(&source, from, &stored, &linked, overrides).remove(0).1
    };

    assert_eq!(price(CopiedFrom::StoredRow, &overridden), "7", "the stored override stays");
    assert_eq!(price(CopiedFrom::LinkedRow(1), &overridden), "7", "a newer version of the same row keeps it");
    assert_eq!(price(CopiedFrom::LinkedRow(1), &ValueWrites::default()), "9", "no override follows the version");
    assert_eq!(price(CopiedFrom::LinkedRow(2), &overridden), "7", "a negotiated price survives a move");
    assert_eq!(price(CopiedFrom::Nothing, &overridden), "7");

    let mut reset = overridden.clone();
    reset.submitted.insert("price".into(), OverrideWrite::Automatic);
    assert_eq!(price(CopiedFrom::StoredRow, &reset), "5", "an explicit reset restores the copied value");
    assert_eq!(price(CopiedFrom::LinkedRow(2), &reset), "9");
    assert_eq!(price(CopiedFrom::Nothing, &reset), "");
    let mut cleared = overridden.clone();
    cleared.submitted.insert("price".into(), OverrideWrite::Manual(String::new()));
    assert_eq!(price(CopiedFrom::StoredRow, &cleared), "");
    assert_eq!(price(CopiedFrom::LinkedRow(2), &cleared), "");
    let mut submitted = overridden;
    submitted.submitted.insert("price".into(), OverrideWrite::Manual("23".into()));
    assert_eq!(price(CopiedFrom::StoredRow, &submitted), "23");
    assert_eq!(price(CopiedFrom::LinkedRow(2), &submitted), "23", "an override in the same write wins");
}

#[test]
fn preview_calculates_from_an_overridden_copied_value() {
    let mut table = projected_invoice();
    table.columns[2].linked_value.as_mut().unwrap().overridable = true;
    let snapshot = ScriptPreviewSnapshot {
        table_name: "invoice".into(),
        scripts: GetTableScriptsResponse {
            scripts: vec![script(
                "total", "int", "(decimal-mul @price 2)",
                vec![dependency("invoice", "invoice", "", "price")],
            )],
        },
        tables: vec![table],
        dependencies: Default::default(),
        source_currencies: HashMap::new(),
        row_data: HashMap::from([("product".into(), "1".into()), ("price".into(), "5".into())]),
    };
    let result = evaluate_script_preview_with_overrides(
        snapshot,
        HashMap::from([("price".into(), "23".into())]),
        &HashSet::from(["price".into()]),
    ).unwrap();
    assert_eq!(result["total"], "46");
}

#[test]
fn invalid_server_types_are_reported_before_evaluation() {
    let snapshot = snapshot(
        vec![column("total", "unknown")],
        vec![script("total", "INT", "(decimal-add 1 2)", vec![])],
    );
    let error = evaluate_script_preview(snapshot, HashMap::new()).unwrap_err();
    assert!(error.to_string().contains("Unknown field type"));
    let mut table = projected_invoice();
    table.columns[0].field_type = "link()".into();
    assert!(linked_value_sources(&table).is_err());
}

#[test]
fn previews_receive_exact_decimals_and_currency_bearing_money() {
    let mut price = column("price", "money");
    price.currency = "EUR".into();
    let snapshot = snapshot(
        vec![price, column("quantity", "numeric"), column("result", "text")],
        vec![script(
            "result",
            "text",
            r#"(if (decimal-eq @quantity (decimal "9007199254740993.125")) (if (money-eq @price (money-new "EUR" (decimal "10.50"))) "EUR" "wrong money") "wrong")"#,
            vec![
                dependency("invoice", "invoice", "", "price"),
                dependency("invoice", "invoice", "", "quantity"),
            ],
        )],
    );
    let result = evaluate_script_preview(snapshot, HashMap::from([
        ("price".into(), "10.50".into()),
        ("quantity".into(), "9007199254740993.125".into()),
    ])).unwrap();
    assert_eq!(result["result"], "EUR");
}

#[test]
fn a_preview_stays_empty_while_a_related_amount_is_missing() {
    use common::proto::kompress::common::{CellValue, Empty, Money, cell_value::Kind};
    use common::proto::kompress::table_script::{
        AggregateOperation as ProtoOperation, HydratedAggregateValue, script_dependency::Operation,
    };

    let mut total = column("total", "money");
    total.currency = "EUR".into();
    let mut sum = dependency("line", "line", "", "price");
    sum.dependency_type = ProtoKind::RelatedAggregate.into();
    sum.via_table = "line".into();
    sum.operation = Some(Operation::AggregateOperation(ProtoOperation::Sum.into()));
    let mut snapshot = snapshot(vec![total], vec![script(
        "total", "money",
        r#"(money-mul @sum(line.price via line) (decimal "2"))"#,
        vec![sum],
    )]);
    let mut preview = |value: Kind| {
        snapshot.dependencies.aggregates = vec![HydratedAggregateValue {
            operation: ProtoOperation::Sum.into(),
            target_table: "line".into(), column: "price".into(), via_table: "line".into(),
            value: Some(CellValue { kind: Some(value) }), field_type: "money".into(),
        }];
        evaluate_script_preview(snapshot.clone(), HashMap::new()).unwrap()["total"].clone()
    };
    assert_eq!(preview(Kind::Empty(Empty {})), "");
    assert_eq!(preview(Kind::Money(Money { amount: "10.50".into(), currency: "EUR".into() })), "21.00");
}

#[test]
fn hydration_keeps_the_server_value_kind_and_requires_a_value() {
    use common::proto::kompress::common::{CellValue, cell_value::Kind};
    let response = HydrateScriptDependenciesResponse {
        columns: vec![HydratedColumnValue {
            target_table: "customers".into(),
            row_id: 7,
            column: "code".into(),
            field_type: "text".into(),
            value: Some(CellValue { kind: Some(Kind::Text("001".into())) }),
        }],
        ..Default::default()
    };
    let cache = ScriptDependencyCache::from_response(response.clone()).unwrap();
    assert_eq!(cache.column_values[&("customers".into(), 7, "code".into())].value,
        CellValue { kind: Some(Kind::Text("001".into())) });
    let mut missing = response;
    missing.columns[0].value = None;
    assert!(ScriptDependencyCache::from_response(missing).is_err());
}

#[test]
fn preview_reports_the_expected_value_without_replacing_the_pin_in_dependents() {
    let mut unit = script(
        "unit", "int", "@price", vec![dependency("invoice", "invoice", "", "price")],
    );
    unit.enforcement = common::blueprint::ScriptEnforcement::Overridable.to_proto();
    let snapshot = snapshot(
        vec![column("price", "int"), column("unit", "int"), column("total", "int")],
        vec![unit, script(
            "total", "int", "(decimal-mul @unit 2)",
            vec![dependency("invoice", "invoice", "", "unit")],
        )],
    );
    let result = evaluate_script_preview_with_overrides(
        snapshot,
        HashMap::from([("price".into(), "10".into()), ("unit".into(), "7".into())]),
        &HashSet::from(["unit".into()]),
    ).unwrap();
    assert_eq!(result["unit"], "10");
    assert_eq!(result["total"], "14");
}

#[test]
fn self_referencing_link_dependencies_require_hydration() {
    let self_link = TableScript::try_from(script(
        "inherited",
        "text",
        r#"(steel_get_column "parent" "name")"#,
        vec![dependency("categories", "parent", "parent", "name")],
    ))
    .unwrap();
    let own_column = TableScript::try_from(script(
        "label",
        "text",
        r#"(steel_get_column "name")"#,
        vec![dependency("categories", "categories", "", "name")],
    ))
    .unwrap();
    assert!(scripts_need_hydration(&[self_link]));
    assert!(!scripts_need_hydration(&[own_column]));
}

#[test]
fn calculated_link_settles_before_reloading_copies_and_dependent_scripts() {
    let mut product = script(
        "product", "link(product)", "@order_product",
        vec![dependency("invoice", "invoice", "", "order_product")],
    );
    product.enforcement = ScriptEnforcement::Overridable.to_proto();
    let mut pending = ScriptWriteBatch {
        scripts: scripts_from_response(GetTableScriptsResponse {
            scripts: vec![
                script("total", "int", "@subtotal", vec![dependency("invoice", "invoice", "", "subtotal")]),
                script("subtotal", "int", "@price", vec![dependency("invoice", "invoice", "", "price")]),
                script("name", "text", r#"(steel_get_column "product" "name")"#,
                    vec![dependency("product", "product", "product", "name")]),
                product,
            ],
        }).unwrap(),
        sources: linked_value_sources(&projected_invoice()).unwrap(),
    };

    let first = pending.take_ready("invoice").unwrap();
    assert!(first.sources.is_empty());
    assert_eq!(first.scripts.len(), 1);
    assert_eq!(first.scripts[0].target_column, "product");
    let second = pending.take_ready("invoice").unwrap();
    assert_eq!(second.sources[0].link_column, "product");
    assert_eq!(second.scripts.iter().map(|script| script.target_column.as_str()).collect::<Vec<_>>(),
        vec!["total", "subtotal", "name"]);
    assert!(scripts_need_hydration(&second.scripts));
    assert!(pending.scripts.is_empty());
}

#[test]
fn preview_keeps_own_and_linked_columns_separate_when_link_names_own_table() {
    let tovar_table = TableDetail {
        name: "Tovar".into(),
        columns: vec![
            column("Tovar", "link(Sk_Osnova)"),
            column("Cena", "numeric"),
            column("Spolu", "numeric"),
        ],
        ..Default::default()
    };
    let osnova_table = TableDetail {
        name: "Sk_Osnova".into(),
        columns: vec![column("Cena", "numeric")],
        ..Default::default()
    };
    let snapshot = ScriptPreviewSnapshot {
        table_name: "Tovar".into(),
        scripts: GetTableScriptsResponse {
            scripts: vec![script(
                "Spolu",
                "numeric",
                r#"(decimal-add (steel_get_column "Cena") (steel_get_column "Tovar" "Cena"))"#,
                vec![
                    dependency("Tovar", "Tovar", "", "Cena"),
                    dependency("Sk_Osnova", "Tovar", "Tovar", "Cena"),
                ],
            )],
        },
        tables: vec![tovar_table, osnova_table],
        dependencies: HydrateScriptDependenciesResponse {
            columns: vec![HydratedColumnValue {
                target_table: "Sk_Osnova".into(),
                row_id: 7,
                column: "Cena".into(),
                value: Some(common::proto::kompress::common::CellValue {
                    kind: Some(common::proto::kompress::common::cell_value::Kind::Decimal("30".into())),
                }),
                field_type: "numeric".into(),
            }],
            aggregates: Vec::new(),
        },
        source_currencies: HashMap::new(),
        row_data: HashMap::from([("Tovar".into(), "7".into()), ("Cena".into(), "12".into())]),
    };

    let result = evaluate_script_preview(snapshot, HashMap::new()).unwrap();
    assert_eq!(result["Spolu"], "42");
}

fn row_money(name: &str, currency: &str) -> ColumnDefinition {
    let mut amount = column(name, "MONEY");
    amount.row_currency = Some(common::proto::kompress::table_definition::RowCurrencyDefinition {
        column: currency.into(),
        ..Default::default()
    });
    amount.rounding = MoneyRounding::HalfUp.into();
    amount
}

#[test]
fn row_currency_rounds_strict_results_using_current_form_values() {
    let mut preview = snapshot(
        vec![row_money("amount", "unit"), row_money("total", "unit")],
        vec![script("total", "MONEY", "(money-div @amount 3)",
            vec![dependency("invoice", "invoice", "", "amount")])],
    );
    preview.row_data.insert("unit".into(), "USD".into());
    for (currency, expected) in [("JPY", "4"), ("EUR", "3.67")] {
        let row = HashMap::from([("unit".into(), currency.into()), ("amount".into(), "11".into())]);
        let result = evaluate_script_preview(preview.clone(), row).unwrap();
        assert_eq!(result["total"], expected);
    }
}

#[test]
fn row_currency_missing_accepts_only_empty_or_zero_money() {
    for (source, expected) in [
        ("@amount", Some("")),
        (r#"(money-new "EUR" 0)"#, Some("")),
        (r#"(money-new "EUR" 1)"#, None),
    ] {
        let preview = snapshot(
            vec![row_money("amount", "unit"), row_money("total", "unit")],
            vec![script("total", "MONEY", source, if source == "@amount" {
                vec![dependency("invoice", "invoice", "", "amount")]
            } else {
                vec![]
            })],
        );
        let result = evaluate_script_preview(preview, HashMap::new());
        match expected {
            Some(value) => assert_eq!(result.unwrap()["total"], value),
            None => assert!(result.is_err()),
        }
    }
}

#[test]
fn row_currency_refuses_mixed_inputs_and_wrong_target_currency() {
    for source in ["(money-add @amount @other)", "@other"] {
        let preview = snapshot(
            vec![row_money("amount", "unit"), row_money("other", "other_unit"), row_money("total", "unit")],
            vec![script("total", "MONEY", source, vec![
                dependency("invoice", "invoice", "", "amount"),
                dependency("invoice", "invoice", "", "other"),
            ])],
        );
        let row = HashMap::from([
            ("unit".into(), "EUR".into()), ("amount".into(), "1".into()),
            ("other_unit".into(), "JPY".into()), ("other".into(), "2".into()),
        ]);
        assert!(evaluate_script_preview(preview, row).is_err());
    }
}

fn table_preview(name: &str, columns: Vec<ColumnDefinition>, scripts: Vec<StoredTableScript>) -> ScriptPreviewSnapshot {
    let mut preview = snapshot(columns, scripts);
    preview.table_name = name.into();
    preview.tables[0].name = name.into();
    preview
}

fn sourced_money(name: &str, fill: CurrencyFill, link: &str, source: &str) -> ColumnDefinition {
    let mut amount = row_money(name, "Mena");
    let currency = amount.row_currency.as_mut().unwrap();
    currency.fill = fill.into();
    currency.source_link_column = link.into();
    currency.source_column = source.into();
    amount
}

fn from_link(link: &str, currency: &str) -> HashMap<String, SourceCurrency> {
    HashMap::from([("Mena".into(), SourceCurrency { link: link.into(), currency: currency.into() })])
}

fn form_row(values: &[(&str, &str)]) -> HashMap<String, String> {
    values.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect()
}

/// A script summing `column` of `table`, and the sum in `currency` it is
/// hydrated with. Without a currency there is nothing to sum.
fn related_sum(target: &str, table: &str, column: &str, amount: &str, currency: &str) -> (StoredTableScript, HydratedAggregateValue) {
    use common::proto::kompress::common::{CellValue, Empty, Money, cell_value::Kind};
    use common::proto::kompress::table_script::{AggregateOperation as ProtoOperation, script_dependency::Operation};

    let mut sum = dependency(table, table, "", column);
    sum.dependency_type = ProtoKind::RelatedAggregate.into();
    sum.via_table = table.into();
    sum.operation = Some(Operation::AggregateOperation(ProtoOperation::Sum.into()));
    let value = if currency.is_empty() {
        Kind::Empty(Empty {})
    } else {
        Kind::Money(Money { amount: amount.into(), currency: currency.into() })
    };
    (
        script(target, "money", &format!(r#"(steel_related_aggregate "sum" "{table}" "{column}" "{table}")"#), vec![sum]),
        HydratedAggregateValue {
            operation: ProtoOperation::Sum.into(),
            target_table: table.into(), column: column.into(), via_table: table.into(),
            value: Some(CellValue { kind: Some(value) }), field_type: "money".into(),
        },
    )
}

/// The order of the warehouse profile, whose currency is chosen on the row or
/// starts from its seller.
fn order_preview(fill: CurrencyFill, currency: &str) -> ScriptPreviewSnapshot {
    let amount = |name| match fill {
        CurrencyFill::DefaultFromSource => sourced_money(name, fill, "Dodavatel", "Currency code"),
        _ => sourced_money(name, fill, "", ""),
    };
    let (mut scripts, aggregates): (Vec<_>, Vec<_>) = [
        related_sum("Spolu bez DPH", "DPH_zakazky", "Zaklad", "100", currency),
        related_sum("Spolu DPH", "DPH_zakazky", "DPH", "23", currency),
        related_sum("Spolu s DPH", "DPH_zakazky", "Spolu", "123", currency),
    ].into_iter().unzip();
    let mut paid = dependency("Zakazka", "Zakazka", "", "Uhradena suma");
    paid.presence_only = true;
    scripts.push(script(
        "Na uhradu", "money",
        r#"(if (has-var? "Uhradena suma") (money-sub (steel_get_column "Spolu s DPH") (steel_get_column "Uhradena suma")) (steel_get_column "Spolu s DPH"))"#,
        vec![paid, dependency("Zakazka", "Zakazka", "", "Spolu s DPH")],
    ));
    let mut preview = table_preview("Zakazka", vec![
        column("Dodavatel", "link(Dodavatelia)"), column("Mena", "currency"),
        amount("Spolu bez DPH"), amount("Spolu DPH"), amount("Spolu s DPH"),
        amount("Uhradena suma"), amount("Na uhradu"),
    ], scripts);
    preview.dependencies.aggregates = aggregates;
    preview
}

const ORDER_TOTALS: [&str; 4] = ["Spolu bez DPH", "Spolu DPH", "Spolu s DPH", "Na uhradu"];

#[test]
fn order_totals_use_the_currency_chosen_on_the_row() {
    for fill in [CurrencyFill::Unspecified, CurrencyFill::Manual, CurrencyFill::DefaultFromSource] {
        for currency in ["EUR", "CZK"] {
            let mut preview = order_preview(fill, currency);
            // The seller's currency only fills an empty field.
            preview.source_currencies = from_link("4", "USD");
            for (paid, due) in [("", "123.00"), ("20", "103.00")] {
                let row = form_row(&[("Dodavatel", "4"), ("Mena", currency), ("Uhradena suma", paid)]);
                let result = evaluate_script_preview(preview.clone(), row).unwrap();
                assert_eq!(ORDER_TOTALS.map(|total| result[total].as_str()), ["100.00", "23.00", "123.00", due]);
            }
        }
    }
}

#[test]
fn order_totals_start_from_the_currency_of_the_seller() {
    for currency in ["EUR", "CZK"] {
        let mut preview = order_preview(CurrencyFill::DefaultFromSource, currency);
        preview.source_currencies = from_link("4", currency);
        let row = form_row(&[("Dodavatel", "4"), ("Mena", ""), ("Uhradena suma", "20")]);
        let result = evaluate_script_preview(preview.clone(), row).unwrap();
        assert_eq!(ORDER_TOTALS.map(|total| result[total].as_str()), ["100.00", "23.00", "123.00", "103.00"]);
        // Another seller was chosen since, and its currency is not known yet.
        let row = form_row(&[("Dodavatel", "5"), ("Mena", ""), ("Uhradena suma", "20")]);
        assert!(evaluate_script_preview(preview, row).is_err());
    }
}

#[test]
fn a_new_order_without_a_currency_has_empty_totals() {
    for fill in [CurrencyFill::Manual, CurrencyFill::DefaultFromSource] {
        for row in [form_row(&[]), form_row(&[("Dodavatel", ""), ("Mena", ""), ("Uhradena suma", "")])] {
            let result = evaluate_script_preview(order_preview(fill, ""), row).unwrap();
            assert_eq!(ORDER_TOTALS.map(|total| result[total].as_str()), [""; 4]);
        }
        // An amount typed before its currency is still an error.
        let row = form_row(&[("Mena", ""), ("Uhradena suma", "20")]);
        assert!(evaluate_script_preview(order_preview(fill, ""), row).is_err());
    }
}

fn vat_line_preview(currency: &str) -> ScriptPreviewSnapshot {
    let amount = |name| sourced_money(name, CurrencyFill::LockedToSource, "Zakazka", "Mena");
    let own = |name| dependency("DPH_zakazky", "DPH_zakazky", "", name);
    let (base, sum) = related_sum("Zaklad", "DPH_polozka", "PC", "100", currency);
    let mut preview = table_preview("DPH_zakazky", vec![
        column("Zakazka", "link(Zakazka)"), column("Sadzba", "numeric"),
        amount("Zaklad"), amount("DPH"), amount("Spolu"),
    ], vec![
        base,
        script("DPH", "money", r#"(money-mul (steel_get_column "Zaklad") (decimal-div (steel_get_column "Sadzba") 100))"#,
            vec![own("Zaklad"), own("Sadzba")]),
        script("Spolu", "money", r#"(money-add (steel_get_column "Zaklad") (steel_get_column "DPH"))"#,
            vec![own("Zaklad"), own("DPH")]),
    ]);
    preview.dependencies.aggregates = vec![sum];
    preview
}

#[test]
fn vat_line_amounts_are_in_the_currency_of_their_order() {
    let amounts = ["Zaklad", "DPH", "Spolu"];
    for currency in ["EUR", "CZK"] {
        let mut preview = vat_line_preview(currency);
        preview.source_currencies = from_link("7", currency);
        // The form has not followed the link yet, or shows the previous one.
        for shown in ["", "USD"] {
            let row = form_row(&[("Zakazka", "7"), ("Sadzba", "23"), ("Mena", shown)]);
            let result = evaluate_script_preview(preview.clone(), row).unwrap();
            assert_eq!(amounts.map(|amount| result[amount].as_str()), ["100.00", "23.00", "123.00"]);
        }
    }
    let row = form_row(&[("Zakazka", ""), ("Sadzba", "23")]);
    let result = evaluate_script_preview(vat_line_preview(""), row).unwrap();
    assert_eq!(amounts.map(|amount| result[amount].as_str()), [""; 3]);
}

fn order_item_columns() -> Vec<ColumnDefinition> {
    let amount = |name| sourced_money(name, CurrencyFill::LockedToSource, "C.Zakazky", "Mena");
    vec![
        column("C.Zakazky", "link(Zakazka)"), column("PocetMJ", "numeric"),
        ColumnDefinition { currency: "EUR".into(), ..column("JPC_karty", "money") },
        amount("JPC"), amount("PC"),
    ]
}

/// An item of the order 7, whose price starts from the card for an order in EUR.
fn order_item_preview(currency: &str) -> ScriptPreviewSnapshot {
    let own = |name| dependency("Tovar", "Tovar", "", name);
    let mut price = script(
        "JPC", "money",
        r#"(if (equal? (steel_get_column "C.Zakazky" "Mena") "EUR") (steel_get_column "JPC_karty") void)"#,
        vec![dependency("Zakazka", "C.Zakazky", "C.Zakazky", "Mena"), own("JPC_karty")],
    );
    price.enforcement = ScriptEnforcement::Overridable.to_proto();
    let mut preview = table_preview("Tovar", order_item_columns(), vec![
        price,
        script("PC", "money", r#"(money-mul (steel_get_column "JPC") (steel_get_column "PocetMJ"))"#,
            vec![own("JPC"), own("PocetMJ")]),
    ]);
    preview.dependencies.columns = vec![HydratedColumnValue {
        target_table: "Zakazka".into(), row_id: 7, column: "Mena".into(), field_type: "currency".into(),
        value: Some(common::proto::kompress::common::CellValue {
            kind: Some(common::proto::kompress::common::cell_value::Kind::Text(currency.into())),
        }),
    }];
    preview.source_currencies = from_link("7", currency);
    preview
}

#[test]
fn order_item_prices_are_in_the_currency_of_their_order() {
    let row = |order: &str, price: &str| form_row(&[
        ("C.Zakazky", order), ("PocetMJ", "2"), ("JPC_karty", "10.5"), ("JPC", price), ("Mena", ""),
    ]);
    let result = evaluate_script_preview(order_item_preview("EUR"), row("7", "")).unwrap();
    assert_eq!((result["JPC"].as_str(), result["PC"].as_str()), ("10.50", "21.00"));

    // An order in another currency takes the price typed on the item.
    let typed = HashSet::from(["JPC".to_string()]);
    let result = evaluate_script_preview_with_overrides(order_item_preview("CZK"), row("7", "250"), &typed).unwrap();
    assert_eq!((result["JPC"].as_str(), result["PC"].as_str()), ("", "500.00"));

    let result = evaluate_script_preview(order_item_preview("EUR"), row("", "")).unwrap();
    assert_eq!((result["JPC"].as_str(), result["PC"].as_str()), ("", ""));
    // A price typed before its order is still an error.
    assert!(evaluate_script_preview_with_overrides(order_item_preview("EUR"), row("", "250"), &typed).is_err());
}

#[test]
fn a_cached_snapshot_does_not_keep_the_currency_of_the_previous_order() {
    let mut preview = vat_line_preview("CZK");
    preview.source_currencies = from_link("7", "EUR");
    let row = form_row(&[("Zakazka", "8"), ("Sadzba", "23"), ("Mena", "CZK")]);
    assert_eq!(evaluate_script_preview(preview, row).unwrap()["Spolu"], "123.00");
}

#[test]
fn hydration_sends_new_amounts_in_the_currency_of_their_order() {
    use common::proto::kompress::common::{CellKind, cell_value::Kind};
    use common::proto::kompress::table_structure::{TableColumn, TableStructureResponse};

    let preview = order_item_preview("CZK");
    let sources = ScriptTableMetadata::from_tables("Tovar", &preview.tables).unwrap().currency_sources;
    let schema = TableStructureResponse { columns: vec![
        TableColumn { name: "C.Zakazky".into(), field_type: "link(Zakazka)".into(), cell_kind: CellKind::Link.into(), ..Default::default() },
        TableColumn {
            name: "JPC".into(), field_type: "money".into(), cell_kind: CellKind::Money.into(),
            currency_column: "Mena".into(), currency_fill: CurrencyFill::LockedToSource.into(),
            currency_source_link: "C.Zakazky".into(), ..Default::default()
        },
    ] };
    let mut row = form_row(&[("C.Zakazky", "7"), ("JPC", "250")]);
    settle_row_currencies(&mut row, &sources, &preview.source_currencies);
    let request = crate::value::convert_hydration_data(&row, &schema).unwrap();
    let Some(Kind::Money(price)) = &request["JPC"].kind else { panic!("money expected") };
    assert_eq!((price.amount.as_str(), price.currency.as_str()), ("250.00", "CZK"));
    assert!(!request.contains_key("Mena"), "a locked currency is no column");
}

/// The currencies resolved for a row, and the reads that needed the server.
async fn resolved(table: &TableDetail, stored: &[(&str, &str)], row: &[(&str, &str)]) -> (HashMap<String, SourceCurrency>, Vec<(String, String)>) {
    let metadata = ScriptTableMetadata::from_tables(&table.name, std::slice::from_ref(table)).unwrap();
    let reads = std::sync::Mutex::new(Vec::new());
    let currencies = resolve_source_currencies(&metadata.currency_sources, &form_row(stored), &form_row(row), |source, link| {
        reads.lock().unwrap().push((source.field, link));
        std::future::ready(Ok("CZK".to_string()))
    }).await.unwrap();
    (currencies, reads.into_inner().unwrap())
}

#[tokio::test]
async fn a_locked_currency_is_read_once_through_the_link_of_the_row() {
    let table = TableDetail { name: "Tovar".into(), columns: order_item_columns(), ..Default::default() };
    let read = |link: &str| vec![("Mena".to_string(), link.to_string())];

    assert_eq!(resolved(&table, &[], &[("C.Zakazky", "7")]).await, (from_link("7", "CZK"), read("7")));
    assert_eq!(resolved(&table, &[], &[("C.Zakazky", "")]).await, (HashMap::new(), vec![]));
    let stored = [("C.Zakazky", "7"), ("Mena", "EUR")];
    assert_eq!(resolved(&table, &stored, &[("C.Zakazky", "7")]).await, (from_link("7", "EUR"), vec![]));
    assert_eq!(resolved(&table, &stored, &[("C.Zakazky", "8")]).await, (from_link("8", "CZK"), read("8")));
}

#[tokio::test]
async fn a_default_currency_is_read_unless_the_row_was_saved_without_one() {
    let table = order_preview(CurrencyFill::DefaultFromSource, "").tables.remove(0);
    let read = |link: &str| vec![("Mena".to_string(), link.to_string())];

    assert_eq!(resolved(&table, &[], &[("Dodavatel", "4"), ("Mena", "")]).await, (from_link("4", "CZK"), read("4")));
    let stored = [("Dodavatel", "4"), ("Mena", "")];
    assert_eq!(resolved(&table, &stored, &[("Dodavatel", "4"), ("Mena", "")]).await, (HashMap::new(), vec![]));
    assert_eq!(resolved(&table, &stored, &[("Dodavatel", "5"), ("Mena", "")]).await, (from_link("5", "CZK"), read("5")));
    let manual = order_preview(CurrencyFill::Manual, "").tables.remove(0);
    assert_eq!(resolved(&manual, &[], &[("Dodavatel", "4")]).await, (HashMap::new(), vec![]));
}

#[tokio::test]
async fn a_currency_locked_to_an_account_is_read_by_the_account_number() {
    use common::proto::kompress::table_definition::ColumnBehavior;
    let table = TableDetail {
        name: "Pohyby".into(),
        columns: vec![
            column("C.Uctu", "link(ledger_accounts)"),
            sourced_money("MD", CurrencyFill::LockedToSource, "C.Uctu", "currency"),
        ],
        column_behaviors: HashMap::from([(
            "C.Uctu".into(), ColumnBehavior { generated_from: "accounting".into(), ..Default::default() },
        )]),
        ..Default::default()
    };
    assert_eq!(resolved(&table, &[], &[("C.Uctu", "311/40/2")]).await,
        (from_link("311/40/2", "CZK"), vec![("Mena".to_string(), "311402".to_string())]));
    assert_eq!(resolved(&table, &[], &[("C.Uctu", "31x")]).await, (from_link("31x", ""), vec![]));
}

#[test]
fn money_without_a_fixed_or_row_currency_is_still_an_error() {
    let preview = snapshot(
        vec![column("total", "money")],
        vec![script("total", "money", r#"(money-new "EUR" 1)"#, vec![])],
    );
    let error = evaluate_script_preview(preview, HashMap::new()).unwrap_err();
    assert!(error.to_string().contains("Money target column has no currency"));

    let preview = snapshot(
        vec![sourced_money("total", CurrencyFill::LockedToSource, "order", "Mena")],
        vec![script("total", "money", r#"(money-new "EUR" 1)"#, vec![])],
    );
    let error = evaluate_script_preview(preview, HashMap::new()).unwrap_err();
    assert!(error.to_string().contains("follows an unknown link 'order'"));
}
