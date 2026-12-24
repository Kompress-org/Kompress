use super::*;
use common::proto::kompress::table_definition::{ColumnDefinition, TableDetail};
use common::proto::kompress::table_script::{
    HydrateScriptDependenciesResponse, HydratedColumnValue, ScriptDependencyKind as ProtoKind,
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
        row_data: HashMap::new(),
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
                conversion: None,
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
    let from = |product: &str, accepted: &[&str]| {
        let row = HashMap::from([("product".to_string(), product.to_string())]);
        let accepted = accepted.iter().map(|link| link.to_string()).collect();
        copied_from(source, &stored, &row, &accepted)
    };

    assert_eq!(from("1", &[]), CopiedFrom::StoredRow);
    assert_eq!(from("2", &[]), CopiedFrom::LinkedRow(2));
    assert_eq!(from("", &[]), CopiedFrom::Nothing);
    assert_eq!(from("1", &["product"]), CopiedFrom::LinkedRow(1));
    assert_eq!(copied_from(source, &HashMap::new(), &HashMap::new(), &HashSet::new()), CopiedFrom::StoredRow);
}

#[tokio::test]
async fn nested_copies_use_the_new_parents_saved_link_even_when_the_child_id_is_unchanged() {
    use common::proto::kompress::tables_data::{GetTableDataResponse, ResolvedTableLink, ResolvedTableLinkVersion};
    let source = |link: &str, output: &str, input: &str| LinkedValueSource {
        link_column: link.into(),
        target_table: link.into(),
        columns: vec![CopiedColumn { output: output.into(), source: input.into(), overridable: false }],
    };
    let sources = [
        source("category", "copied_rate", "rate"),
        source("product", "category", "category_id"),
    ];
    for old_id in ["12", "13"] {
        let stored = HashMap::from([
            ("product".into(), "1".into()), ("category".into(), old_id.into()),
            ("copied_rate".into(), "5".into()),
        ]);
        let mut row = stored.clone();
        row.insert("product".into(), "2".into());
        let values = resolve_linked_values(
            &sources, &stored, &row, &HashSet::new(), &ValueWrites::default(),
            async |table: String, id: i64, version: i64| {
                let mut linked = GetTableDataResponse::default();
                match (table.as_str(), id, version) {
                    ("product", 2, 0) => {
                        linked.data.insert("category_id".into(), "12".into());
                        linked.resolved_links.insert("category_id".into(), ResolvedTableLink {
                            id: 12,
                            saved: Some(ResolvedTableLinkVersion { version: 3, ..Default::default() }),
                            ..Default::default()
                        });
                    }
                    ("category", 12, 3) => {
                        linked.data.insert("rate".into(), "9".into());
                    }
                    _ => panic!("unexpected lookup for {table} {id} at version {version}"),
                }
                Ok(linked)
            },
        ).await.unwrap();
        assert_eq!(values["category"], "12");
        assert_eq!(values["copied_rate"], "9");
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
fn stored_manual_choices_share_a_baseline_and_require_a_valid_source() {
    use common::proto::kompress::tables_data::{OverrideSource, ValueOverride};
    let overrides = ValueWrites::from_stored(&[
        ValueOverride {
            column: "price".into(),
            expected_value: "5".into(),
            actual_value: "7".into(),
            source: OverrideSource::CopiedLinkedValue as i32,
            ..Default::default()
        },
        ValueOverride {
            column: "total".into(),
            expected_value: "1".into(),
            actual_value: "2".into(),
            source: OverrideSource::Script as i32,
            ..Default::default()
        },
    ]).unwrap();
    assert!(ValueWrites::from_stored(&[ValueOverride::default()]).is_err());
    assert_eq!(overrides.stored_manual, HashMap::from([
        ("price".to_string(), "5".to_string()), ("total".to_string(), "1".to_string()),
    ]));
    assert!(overrides.submitted.is_empty());
}

#[test]
fn explicit_version_acceptance_includes_manually_pinned_links() {
    use common::proto::kompress::common::{CellValue, LinkValue, cell_value::Kind};
    let cell = |kind| CellValue { kind: Some(kind) };
    let accepted = common::cell_input::accepted_link_value(1, 2).unwrap();
    let data = HashMap::from([
        ("direct".into(), accepted.clone().into()),
        ("manual".into(), CellWrite::manual(accepted)),
        ("unversioned".into(), cell(Kind::Link(LinkValue { id: 1, version: None })).into()),
        ("automatic".into(), CellWrite::automatic()),
    ]);
    assert_eq!(accepted_link_columns(&data), HashSet::from(["direct".into(), "manual".into()]));
}

#[test]
fn write_overlay_separates_modes_before_calculating_strict_dependents() {
    use common::proto::kompress::common::{CellValue, Empty, cell_value::Kind};
    let cell = |kind| CellValue { kind: Some(kind) };
    let request = HashMap::from([
        ("quantity".into(), cell(Kind::Integer(3)).into()),
        ("price".into(), CellWrite::manual(cell(Kind::Integer(5)))),
        ("margin".into(), CellWrite::manual(cell(Kind::Empty(Empty {})))),
        ("batch".into(), CellWrite::automatic()),
    ]);
    let mut row = HashMap::new();
    let modes = overlay_request_values(&mut row, &request).unwrap();
    assert_eq!(row, HashMap::from([
        ("quantity".into(), "3".into()), ("price".into(), "5".into()), ("margin".into(), String::new()),
    ]));
    assert_eq!(modes["price"], OverrideWrite::Manual("5".into()));
    assert_eq!(modes["margin"], OverrideWrite::Manual(String::new()));
    assert_eq!(modes["batch"], OverrideWrite::Automatic);
    assert!(!modes.contains_key("quantity"));
    for invalid in [CellWrite::default(), CellWrite::manual(CellValue::default())] {
        assert!(overlay_request_values(&mut row, &HashMap::from([("price".into(), invalid)])).is_err());
    }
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
    let stored_manual = HashMap::from([("product".to_string(), "5".into())]);
    let selected = select_scripts_for_write(
        first.scripts.clone(), "invoice", Some(42),
        &HashMap::from([("product".into(), OverrideWrite::Automatic)]), &stored_manual, &mut HashSet::new(),
    );
    assert_eq!(selected.len(), 1);

    let second = pending.take_ready("invoice").unwrap();
    assert_eq!(second.sources[0].link_column, "product");
    assert_eq!(second.scripts.iter().map(|script| script.target_column.as_str()).collect::<Vec<_>>(),
        vec!["total", "subtotal", "name"]);
    assert!(scripts_need_hydration(&second.scripts));
    assert!(pending.scripts.is_empty());
}

#[test]
fn write_selection_respects_touched_chains_without_recomputing_untouched_overridables() {
    let strict_nc = TableScript::try_from(script(
        "nc",
        "int",
        "(decimal-mul @jnc @qty)",
        vec![
            dependency("tovar", "tovar", "", "jnc"),
            dependency("tovar", "tovar", "", "qty"),
        ],
    ))
    .unwrap();
    let mut margin_proto = script(
        "margin",
        "int",
        "@nc",
        vec![dependency("tovar", "tovar", "", "nc")],
    );
    margin_proto.enforcement = common::blueprint::ScriptEnforcement::Overridable.to_proto();
    let overridable_margin = TableScript::try_from(margin_proto).unwrap();

    // Unrelated edit ("note"): strict `nc` still runs, but untouched `margin` does not.
    let mut touched = HashSet::from(["note".to_string()]);
    let selected = select_scripts_for_write(
        vec![strict_nc.clone(), overridable_margin.clone()],
        "tovar",
        Some(42),
        &HashMap::new(),
        &HashMap::new(),
        &mut touched,
    );
    assert_eq!(
        selected.iter().map(|script| script.target_column.as_str()).collect::<Vec<_>>(),
        vec!["nc"]
    );

    // A partial reference refresh keeps the negotiated margin, even when
    // its dependency changed. Downstream calculations read the stored value.
    let selected = select_scripts_for_write(
        vec![overridable_margin.clone(), strict_nc.clone()],
        "tovar",
        Some(42),
        &HashMap::new(),
        &HashMap::from([("margin".to_string(), "10".into())]),
        &mut HashSet::from(["jnc".to_string()]),
    );
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0].target_column, "nc");

    for mode in [OverrideWrite::Automatic, OverrideWrite::Manual("10".into()), OverrideWrite::Manual(String::new())] {
        let recalculate = !matches!(mode, OverrideWrite::Manual(_));
        let selected = select_scripts_for_write(
            vec![overridable_margin.clone()], "tovar", Some(42),
            &HashMap::from([("margin".to_string(), mode)]),
            &HashMap::from([("margin".to_string(), "10".into())]), &mut HashSet::new(),
        );
        assert_eq!(!selected.is_empty(), recalculate);
    }

    // Changing copied linked value `jnc` flows through strict `nc` into overridable `margin`.
    let mut touched = HashSet::from(["jnc".to_string()]);
    let selected = select_scripts_for_write(
        vec![overridable_margin, strict_nc],
        "tovar",
        Some(42),
        &HashMap::new(),
        &HashMap::new(),
        &mut touched,
    );
    assert_eq!(
        selected.iter().map(|script| script.target_column.as_str()).collect::<Vec<_>>(),
        vec!["margin", "nc"]
    );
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
        row_data: HashMap::from([("Tovar".into(), "7".into()), ("Cena".into(), "12".into())]),
    };

    let result = evaluate_script_preview(snapshot, HashMap::new()).unwrap();
    assert_eq!(result["Spolu"], "42");
}

#[test]
fn approval_covers_only_the_strict_results_the_user_reviewed() {
    use common::proto::kompress::common::CellKind;
    use common::proto::kompress::table_structure::{TableColumn, TableStructureResponse};
    let schema = TableStructureResponse { columns: vec![
        TableColumn { name: "total".into(), field_type: "money".into(), currency: "EUR".into(),
            cell_kind: CellKind::Money as i32, ..Default::default() },
        TableColumn { name: "units".into(), field_type: "numeric".into(),
            cell_kind: CellKind::Decimal as i32, ..Default::default() },
    ] };
    let writes = |total: &str| common::cell_input::value_writes([
        ("total".into(), common::cell_input::convert_input_value(
            total, CellKind::Money, &FieldType::parse("money").unwrap(), "EUR",
        ).unwrap()),
        ("units".into(), common::cell_input::convert_input_value(
            "1.0", CellKind::Decimal, &FieldType::parse("numeric").unwrap(), "",
        ).unwrap()),
    ]);
    let mut reviewed = HashMap::from([("total".into(), "50".into()), ("units".into(), "1".into())]);
    assert!(script_changes(&reviewed, &writes("50.00"), &schema).unwrap().is_empty());
    let changes = script_changes(&reviewed, &writes("55"), &schema).unwrap();
    assert_eq!(changes, [ScriptChange {
        column: "total".into(), before: "50.00".into(), after: "55.00".into(), currency: "EUR".into(),
    }]);
    reviewed.insert("total".into(), changes[0].after.clone());
    assert!(script_changes(&reviewed, &writes("55.00"), &schema).unwrap().is_empty());
    assert_eq!(script_changes(&reviewed, &writes("56"), &schema).unwrap()[0].after, "56.00");
    assert_eq!(script_changes(&reviewed, &writes(""), &schema).unwrap()[0].after, "");
    reviewed.insert("total".into(), String::new());
    assert_eq!(script_changes(&reviewed, &writes("0"), &schema).unwrap()[0].after, "0.00");
    assert!(script_changes(&reviewed, &HashMap::new(), &schema).is_err());
    let mut invalid = writes("0");
    invalid.insert("total".into(), common::cell_input::convert_input_value(
        "55", CellKind::Money, &FieldType::parse("money").unwrap(), "USD",
    ).unwrap().into());
    assert!(script_changes(&reviewed, &invalid, &schema).is_err());
    invalid.insert("total".into(), CellWrite::automatic());
    assert!(script_changes(&reviewed, &invalid, &schema).is_err());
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

#[test]
fn row_currency_strict_writes_and_review_keep_the_locked_currency() {
    use common::proto::kompress::common::{CellKind, CurrencyFill, cell_value::Kind};
    use common::proto::kompress::table_structure::{TableColumn, TableStructureResponse};
    let schema = TableStructureResponse { columns: vec![
        TableColumn {
            name: "total".into(), field_type: "money".into(), cell_kind: CellKind::Money as i32,
            currency_column: "unit".into(), currency_fill: CurrencyFill::LockedToSource.into(),
            currency_source_link: "account".into(), ..Default::default()
        },
    ] };
    let targets = HashSet::from(["total".into()]);
    let row = HashMap::from([("unit".into(), "EUR".into())]);
    let reviewed = HashMap::from([("total".into(), "5.00".into())]);
    let writes = strict_script_writes(reviewed.clone(), &targets, &row, &schema).unwrap();
    let Some(Kind::Money(money)) = &writes["total"].plain_value().unwrap().kind else { panic!() };
    assert_eq!(money.currency, "EUR");
    assert!(script_changes(&reviewed, &writes, &schema).unwrap().is_empty());
    let preview = snapshot(vec![row_money("total", "unit")], vec![]);
    let metadata = ScriptTableMetadata::from_tables("invoice", &preview.tables).unwrap();
    let other = HashMap::from([("unit".into(), "JPY".into())]);
    assert!(metadata.validate_money_inputs(&other, &writes).is_err());
    let blank = HashMap::from([("total".into(), String::new())]);
    let writes = strict_script_writes(blank.clone(), &targets, &HashMap::new(), &schema).unwrap();
    assert!(matches!(writes["total"].plain_value().unwrap().kind, Some(Kind::Empty(_))));
    assert!(script_changes(&blank, &writes, &schema).unwrap().is_empty());
}
