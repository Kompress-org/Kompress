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
    use common::proto::kompress::tables_data::{GetTableDataResponse, ResolvedLinkValues, ResolvedTableLink};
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
            &sources, &stored, &row, &ValueWrites::default(), &HashMap::new(),
            async |table: String, id: i64| {
                assert_eq!((table.as_str(), id), ("product", 2), "never fetch a nested generation");
                let mut linked = GetTableDataResponse::default();
                linked.data.insert("category_id".into(), "12".into());
                let tax = ResolvedLinkValues {
                    data: HashMap::from([("rate".into(), "9".into())]),
                    ..Default::default()
                };
                linked.resolved_links.insert("category_id".into(), ResolvedTableLink {
                    id: 12,
                    effective: Some(ResolvedLinkValues {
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
        GetTableDataResponse, ResolvedLinkValues, ResolvedTableLink, ResolvedTableLinkStatus,
    };
    let sources = [
        projection("product", "category", "category_id"),
        projection("category", "rate", "rate"),
    ];
    let result = resolve_linked_values(
        &sources, &HashMap::new(), &HashMap::from([("product".into(), "2".into())]), &ValueWrites::default(),
        &HashMap::new(),
        async |table: String, id: i64| {
            assert_eq!((table.as_str(), id), ("product", 2));
            let mut linked = GetTableDataResponse::default();
            linked.data.insert("category_id".into(), "12".into());
            linked.resolved_links.insert("category_id".into(), ResolvedTableLink {
                id: 12, status: ResolvedTableLinkStatus::Restricted.into(),
                effective: Some(ResolvedLinkValues::default()),
                ..Default::default()
            });
            Ok(linked)
        },
    ).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn deep_preview_continues_only_through_a_live_lookup_at_the_same_revision() {
    use common::proto::kompress::tables_data::{GetTableDataResponse, ResolvedLinkValues, ResolvedTableLink};
    let sources = [
        projection("product", "category", "category_id"),
        projection("category", "tax", "tax_id"),
        projection("tax", "region", "region_id"),
        projection("region", "rate", "rate"),
    ];
    let selected = HashMap::from([("product".to_owned(), "2".to_owned())]);
    for (again, live, revision) in [
        (false, true, 7), (false, true, 8), (false, false, 7),
        (true, true, 7), (true, true, 8), (true, false, 7),
    ] {
        // Accepting the saved product again walks the same way as selecting it.
        let (stored, accepted) = if again {
            (selected.clone(), reviewed(&[("product", 2, 4)]))
        } else {
            (HashMap::new(), HashMap::new())
        };
        let result = resolve_linked_values(
            &sources, &stored, &selected, &ValueWrites::default(), &accepted,
            async |table: String, id: i64| {
                let mut row = GetTableDataResponse::default();
                let (column, target, effective) = match (table.as_str(), id) {
                    ("product", 2) => {
                        row.data.insert("row_revision".into(), "4".into());
                        let tax = ResolvedLinkValues {
                            data: HashMap::from([("region_id".into(), "3".into())]),
                            source_revision: 7, live, ..Default::default()
                        };
                        ("category_id", 12, ResolvedLinkValues {
                            data: HashMap::from([("tax_id".into(), "42".into())]),
                            links: HashMap::from([("tax_id".into(), tax)]),
                            live, ..Default::default()
                        })
                    }
                    ("tax", 42) if live => {
                        row.data.insert("row_revision".into(), revision.to_string());
                        ("region_id", 3, ResolvedLinkValues {
                            data: HashMap::from([("rate".into(), "9".into())]),
                            ..Default::default()
                        })
                    }
                    _ => panic!("unexpected live read of {table} #{id}"),
                };
                row.data.insert(column.into(), target.to_string());
                row.resolved_links.insert(column.into(), ResolvedTableLink {
                    id: target, effective: Some(effective), ..Default::default()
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

fn reviewed(links: &[(&str, i64, i64)]) -> HashMap<String, ReviewedLink> {
    links.iter()
        .map(|&(column, id, revision)| (column.to_owned(), ReviewedLink::new(id, revision).unwrap()))
        .collect()
}

/// The price an invoice copies from product 1, which costs 9 at revision 8. The
/// saved invoice accepted it earlier at 5.
async fn copied_price(
    source: &LinkedValueSource,
    product: &str,
    overrides: &ValueWrites,
    accepted: &[(&str, i64, i64)],
) -> Result<String> {
    use common::proto::kompress::tables_data::GetTableDataResponse;
    let stored = HashMap::from([("product".to_owned(), "1".to_owned()), ("price".to_owned(), "5".to_owned())]);
    let row = HashMap::from([("product".to_owned(), product.to_owned())]);
    let values = resolve_linked_values(
        std::slice::from_ref(source), &stored, &row, overrides, &reviewed(accepted),
        |table, id| {
            assert_eq!((table.as_str(), id), ("product", 1));
            std::future::ready(Ok(GetTableDataResponse {
                data: HashMap::from([("row_revision".into(), "8".into()), ("price".into(), "9".into())]),
                ..Default::default()
            }))
        },
    ).await?;
    Ok(values["price"].clone())
}

#[tokio::test]
async fn an_accepted_link_copies_the_reviewed_values_while_its_record_stays_the_same() {
    let source = &linked_value_sources(&projected_invoice()).unwrap()[0];
    let none = ValueWrites::default();
    assert_eq!(copied_price(source, "1", &none, &[]).await.unwrap(), "5", "an unchanged link keeps its copies");
    let price = copied_price(source, "1", &none, &[("product", 1, 8)]).await.unwrap();
    assert_eq!(price, "9");

    // The form then calculates with the accepted value.
    let snapshot = snapshot(
        vec![column("price", "INT"), column("total", "INT")],
        vec![script("total", "INT", "(decimal-mul @price 2)", vec![dependency("invoice", "invoice", "", "price")])],
    );
    let result = evaluate_script_preview(snapshot, HashMap::from([("price".into(), price)])).unwrap();
    assert_eq!(result["total"], "18");
}

#[tokio::test]
async fn an_accepted_link_never_copies_another_revision_or_record() {
    let source = &linked_value_sources(&projected_invoice()).unwrap()[0];
    for (product, accepted, refused) in [
        ("1", ("product", 1, 7), InvalidValue::OtherRevision), // the record changed after the review
        ("1", ("product", 1, 9), InvalidValue::OtherRevision),
        ("2", ("product", 1, 8), InvalidValue::OtherRecord), // another record was selected after it
        ("1", ("product", 2, 8), InvalidValue::OtherRecord),
        ("", ("product", 1, 8), InvalidValue::OtherRecord), // the link was emptied
    ] {
        let error = copied_price(source, product, &ValueWrites::default(), &[accepted]).await.unwrap_err();
        assert_eq!(error.downcast_ref::<InvalidValue>(), Some(&refused), "{product:?} {accepted:?}");
    }
}

#[tokio::test]
async fn a_batch_reads_only_the_accepted_links_of_its_own_sources() {
    let source = &linked_value_sources(&projected_invoice()).unwrap()[0];
    // The customer belongs to another batch and is not part of this row.
    let other = ("customer", 7, 3);
    let none = ValueWrites::default();
    assert_eq!(copied_price(source, "1", &none, &[other]).await.unwrap(), "5");
    assert_eq!(copied_price(source, "1", &none, &[other, ("product", 1, 8)]).await.unwrap(), "9");
}

#[tokio::test]
async fn accepting_a_link_keeps_manual_values_until_they_are_reset() {
    let source = overridable_source();
    let accepted = [("product", 1, 8)];
    // The saved invoice has its own price of 5 above a copied 3.
    let saved = ValueWrites {
        stored_manual: HashMap::from([("price".to_owned(), "3".to_owned())]), ..Default::default()
    };
    assert_eq!(copied_price(&source, "1", &saved, &accepted).await.unwrap(), "5");
    for (write, price) in [(OverrideWrite::Manual("23".into()), "23"), (OverrideWrite::Automatic, "9")] {
        let mut overrides = saved.clone();
        overrides.submitted.insert("price".into(), write);
        assert_eq!(copied_price(&source, "1", &overrides, &accepted).await.unwrap(), price);
    }
}

#[tokio::test]
async fn accepting_a_link_renews_its_nested_copies_and_never_a_copied_link_alone() {
    use common::proto::kompress::tables_data::{GetTableDataResponse, ResolvedLinkValues, ResolvedTableLink};
    let sources = [projection("product", "category", "category_id"), projection("category", "rate", "rate")];
    let stored = HashMap::from([
        ("product".to_owned(), "1".to_owned()), ("category".to_owned(), "12".to_owned()),
        ("rate".to_owned(), "5".to_owned()),
    ]);
    let copies = async |accepted: &[(&str, i64, i64)]| resolve_linked_values(
        &sources, &stored, &stored, &ValueWrites::default(), &reviewed(accepted),
        |table, id| {
            assert_eq!((table.as_str(), id), ("product", 1), "never fetch a nested generation");
            std::future::ready(Ok(GetTableDataResponse {
                data: HashMap::from([("row_revision".into(), "8".into()), ("category_id".into(), "12".into())]),
                resolved_links: HashMap::from([("category_id".into(), ResolvedTableLink {
                    id: 12,
                    effective: Some(ResolvedLinkValues {
                        data: HashMap::from([("rate".into(), "9".into())]),
                        source_revision: 6,
                        ..Default::default()
                    }),
                    ..Default::default()
                })]),
                ..Default::default()
            }))
        },
    ).await;

    let unchanged = copies(&[]).await.unwrap();
    assert_eq!((unchanged["category"].as_str(), unchanged["rate"].as_str()), ("12", "5"));
    let renewed = copies(&[("product", 1, 8)]).await.unwrap();
    assert_eq!((renewed["category"].as_str(), renewed["rate"].as_str()), ("12", "9"));
    for accepted in [&[("category", 12, 6)][..], &[("product", 1, 8), ("category", 12, 6)]] {
        let error = copies(accepted).await.unwrap_err();
        assert_eq!(error.downcast_ref::<InvalidValue>(), Some(&InvalidValue::OtherRecord), "{accepted:?}");
    }
}

/// What a form row with this customer and a quantity of 12 sends.
fn hydration(
    customer: &str,
    accepted: &[(&str, i64, i64)],
) -> Result<common::proto::kompress::table_script::HydrateScriptDependenciesRequest, InvalidValue> {
    use common::proto::kompress::common::CellKind;
    use common::proto::kompress::table_structure::{TableColumn, TableStructureResponse};
    let schema = TableStructureResponse {
        columns: [("customer", "link(customers)", CellKind::Link), ("quantity", "int", CellKind::Integer)]
            .map(|(name, field_type, kind)| TableColumn {
                name: name.into(), field_type: field_type.into(), cell_kind: kind as i32, ..Default::default()
            })
            .into(),
    };
    let row = HashMap::from([
        ("customer".to_owned(), customer.to_owned()), ("quantity".to_owned(), "12".to_owned()),
    ]);
    crate::grpc::hydration_request(
        "firma".into(), "orders".into(), 5, crate::value::convert_hydration_data(&row, &schema).unwrap(),
        reviewed(accepted),
    )
}

#[test]
fn a_reviewed_link_is_accepted_again_while_its_record_stays_the_same() {
    use common::proto::kompress::common::{AcceptLink, LinkValue, cell_value::Kind};
    for (id, revision) in [(12, 8), (i64::MAX, 9_007_199_254_740_993)] {
        let request = hydration(&id.to_string(), &[("customer", id, revision)]).unwrap();
        assert_eq!(request.row_data["customer"].kind, Some(Kind::Link(LinkValue { id })));
        assert_eq!(
            request.accepted_links,
            HashMap::from([("customer".to_owned(), AcceptLink { id, reviewed_revision: revision })])
        );
    }
}

#[test]
fn a_link_that_was_only_selected_is_never_accepted() {
    use common::proto::kompress::common::{LinkValue, cell_value::Kind};
    let request = hydration("12", &[]).unwrap();
    assert_eq!(request.row_data["customer"].kind, Some(Kind::Link(LinkValue { id: 12 })));
    assert!(request.accepted_links.is_empty());
    assert_eq!(require_selected_links(&HashMap::from([("customer".into(), "12".into())]), &HashMap::new()), Ok(()));
}

#[test]
fn a_reviewed_link_to_another_record_than_the_row_is_refused() {
    for (customer, column) in [
        ("13", "customer"), // another record was selected after the review
        ("", "customer"),   // the link was emptied
        ("12", "supplier"), // the row has no such column
        ("12", "quantity"), // the same number, but no link
    ] {
        assert_eq!(hydration(customer, &[(column, 12, 8)]).unwrap_err(), InvalidValue::OtherRecord, "{customer} {column}");
    }
    // One wrong selection refuses the whole preview instead of being left out.
    assert!(hydration("12", &[("customer", 12, 8), ("supplier", 12, 8)]).is_err());

    let links = reviewed(&[("customer", 12, 8)]);
    for (customer, expected) in [
        (Some("12"), Ok(())),
        (Some("13"), Err(InvalidValue::OtherRecord)),
        (Some(""), Err(InvalidValue::OtherRecord)),
        (None, Err(InvalidValue::OtherRecord)),
    ] {
        let row = customer.map(|id| ("customer".to_owned(), id.to_owned())).into_iter().collect();
        assert_eq!(require_selected_links(&row, &links), expected, "{customer:?}");
    }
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
