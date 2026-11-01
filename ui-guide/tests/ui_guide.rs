use std::collections::BTreeSet;
use ui_guide::{catalog::*, protocol::*, snapshot::*, types::*};

#[test]
fn ui_guide_manifest_has_no_network_or_server_dependencies() {
    let manifest: toml::Value = toml::from_str(include_str!("../Cargo.toml")).unwrap();
    fn inspect(value: &toml::Value) {
        if let Some(table) = value.as_table() {
            for (key, value) in table {
                if matches!(
                    key.as_str(),
                    "dependencies" | "dev-dependencies" | "build-dependencies"
                ) {
                    for (name, definition) in value.as_table().unwrap() {
                        let package = definition
                            .get("package")
                            .and_then(toml::Value::as_str)
                            .unwrap_or(name);
                        assert!(
                            ![
                                "common",
                                "tonic",
                                "tonic-prost",
                                "sqlx",
                                "reqwest",
                                "hyper",
                                "ureq",
                                "surf"
                            ]
                            .contains(&package),
                            "forbidden dependency"
                        );
                    }
                } else {
                    inspect(value);
                }
            }
        }
    }
    inspect(&manifest);
    assert_eq!(manifest["features"]["default"].as_array().unwrap().len(), 0);
    assert_eq!(
        manifest["dependencies"]["tokio"]["optional"].as_bool(),
        Some(true)
    );
    assert_eq!(
        manifest["dependencies"]["rmcp"]["default-features"].as_bool(),
        Some(false)
    );
    assert_eq!(
        manifest["dependencies"]["rmcp"]["features"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect::<Vec<_>>(),
        ["server", "transport-io"]
    );
}
fn reference(id: DestinationId) -> DestinationRef {
    DestinationRef { id, table: None }
}
fn destination(id: DestinationId, requirement: Requirement) -> Destination {
    Destination {
        destination: reference(id),
        page: PageKind::Intro,
        label_key: FluentKey::new("test-label").unwrap(),
        labels: DestinationLabels { en: "label", sk: "label", cs: "label" },
        clients: vec![ClientKind::Tui],
        requirement,
    }
}
#[test]
fn ui_guide_route_checks_all_nodes_and_edges() {
    let graph = Catalog {
        destinations: vec![
            destination(DestinationId::Intro, Requirement::Authenticated),
            destination(DestinationId::Admin, Requirement::Area(StructArea::Role)),
            destination(DestinationId::Accounting, Requirement::Authenticated),
        ],
        edges: vec![
            Edge {
                from: reference(DestinationId::Intro),
                to: reference(DestinationId::Admin),
                client: ClientKind::Tui,
                step: StepKind::Action(ActionId::Select),
                instruction: None,
                then: None,
                requirement: Requirement::Authenticated,
            },
            Edge {
                from: reference(DestinationId::Admin),
                to: reference(DestinationId::Accounting),
                client: ClientKind::Tui,
                step: StepKind::instruction(InstructionId::InspectCurrentPage),
                instruction: None,
                then: None,
                requirement: Requirement::Authenticated,
            },
        ],
        workflows: vec![],
    };
    assert_eq!(
        graph
            .route(
                &reference(DestinationId::Intro),
                &reference(DestinationId::Accounting),
                ClientKind::Tui,
                |_| true
            )
            .unwrap()
            .len(),
        2
    );
    let only_auth = |r: &Requirement| matches!(r, Requirement::Authenticated);
    assert!(
        graph
            .route(
                &reference(DestinationId::Intro),
                &reference(DestinationId::Accounting),
                ClientKind::Tui,
                only_auth
            )
            .is_none()
    );
    assert!(
        graph
            .route(
                &reference(DestinationId::Admin),
                &reference(DestinationId::Admin),
                ClientKind::Tui,
                only_auth
            )
            .is_none()
    );
    assert!(
        graph
            .route(
                &reference(DestinationId::Intro),
                &reference(DestinationId::Accounting),
                ClientKind::Gui,
                |_| true
            )
            .is_none()
    );
    let mut blocked_edge = graph.clone();
    blocked_edge.edges[0].requirement = Requirement::Area(StructArea::User);
    assert!(
        blocked_edge
            .route(
                &reference(DestinationId::Intro),
                &reference(DestinationId::Accounting),
                ClientKind::Tui,
                only_auth
            )
            .is_none()
    );
    assert!(
        graph
            .route(
                &reference(DestinationId::Intro),
                &reference(DestinationId::Diagnostics),
                ClientKind::Tui,
                |_| true
            )
            .is_none()
    );
    assert!(!evaluate(&Requirement::AllOf(vec![]), &|_| true));
    assert!(!evaluate(&Requirement::AnyOf(vec![]), &|_| true));
}
#[test]
fn ui_guide_search_hides_denied_names_and_unknown_query() {
    let graph = Catalog {
        destinations: vec![
            destination(DestinationId::Intro, Requirement::Authenticated),
            destination(DestinationId::Admin, Requirement::Area(StructArea::Role)),
        ],
        ..Catalog::default()
    };
    assert!(
        graph
            .search(
                "admin",
                ClientKind::Tui,
                |r| matches!(r, Requirement::Authenticated),
            )
            .is_empty()
    );
    assert!(
        graph
            .search(
                "SENTINEL_HIDDEN",
                ClientKind::Tui,
                |_| true,
            )
            .is_empty()
    );
    assert_eq!(
        graph
            .search("intro", ClientKind::Tui, |_| true)
            .len(),
        1
    );
}
#[test]
fn ui_guide_protocol_unknown_ids_are_rejected_without_echo() {
    for input in [
        r#"{"tool":"how_to","arguments":{"workflow":"SENTINEL_SCRIPT"}}"#,
        r#"{"tool":"route_to","arguments":{"destination":{"id":"SENTINEL_DEFAULT","table":null}}}"#,
        r#"{"tool":"module_status","arguments":{"module":"SENTINEL_LITERAL"}}"#,
        r#"{"tool":"SENTINEL_ERROR","arguments":{}}"#,
        r#"{"tool":"explain_error","arguments":{"key":"server-known-key","SENTINEL_ARGS":"private"}}"#,
        r#"{"tool":"where_am_i","arguments":{},"profile":"SENTINEL_PROFILE"}"#,
    ] {
        let error = GuideRequest::parse(input.as_bytes()).unwrap_err();
        assert_eq!(error, GuideError::InvalidRequest);
        assert!(!serde_json::to_string(&error).unwrap().contains("SENTINEL"));
    }
    for id in DestinationId::ALL {
        assert_eq!(id.as_str().parse::<DestinationId>().unwrap(), *id);
    }
    assert_eq!(
        GuideRequest::parse(br#"{"tool":"where_am_i","arguments":{}}"#)
            .unwrap()
            .tool_name(),
        "where_am_i"
    );
    assert!(GuideRequest::parse(&vec![b' '; MAX_MESSAGE_BYTES + 1]).is_err());
}
#[test]
fn ui_guide_listing_keeps_what_fits_and_says_so() {
    let (kept, truncated) = fit_listing(vec!["x"; 3]);
    assert_eq!(kept.len(), 3);
    assert!(!truncated);

    let (kept, truncated) = fit_listing(vec!["x".repeat(1024); 100]);
    assert!(truncated);
    assert!(kept.len() < 100);
    assert!(serde_json::to_vec(&kept).unwrap().len() < MAX_MESSAGE_BYTES);
}
#[test]
fn ui_guide_effective_keys_follow_mode_precedence() {
    let binding = |mode, key, action| ModeBinding { mode, key, action, description: "" };
    let bindings = [
        binding("common", "ctrl+s", ActionId::Exit),
        binding("nor", "ctrl+s", ActionId::Save),
        binding("nor", "g", ActionId::Select),
        binding("common", "g s", ActionId::Exit),
        binding("palette", "x", ActionId::Exit),
    ];
    let keys = effective_keys(&["nor", "common"], &bindings);
    let of = |key: &str| -> Vec<&ActiveAction> {
        keys.iter().filter(|row| row.keys.iter().any(|k| k == key)).map(|row| &row.action).collect()
    };
    assert!(matches!(of("ctrl+s")[..], [ActiveAction::Action(ActionId::Save)]));
    assert!(of("g s").is_empty());
    assert!(of("x").is_empty());
    assert_eq!(of("g").len(), 1);
}
fn snapshot() -> UiSnapshot {
    UiSnapshot {
        client_kind: ClientKind::Tui,
        logged_in: true,
        page: PageKind::Intro,
        current_table: None,
        mode: ModeKind::Normal,
        focus: FocusKind::Button,
        overlay: OverlayKind::None,
        active_keys: vec![ActiveKey {
            keys: vec!["Enter".into()],
            action: ActiveAction::Action(ActionId::Select),
            description: "Select".into(),
        }],
        language: Language::English,
    }
}
#[test]
fn ui_guide_snapshot_allowlist_and_hostile_state() {
    // Simulates payload-bearing client state. Projection can only select the
    // snapshot fields, never serialize these other values.
    let hostile = serde_json::json!({"script_source":"SENTINEL_SCRIPT", "validation_literal":"SENTINEL_VALIDATION",
        "description":"SENTINEL_DESCRIPTION", "default":"SENTINEL_DEFAULT", "error_args":"SENTINEL_ARGS", "hidden_table_link":"SENTINEL_HIDDEN"});
    let mut snapshot = snapshot();
    snapshot.set_current_table(hostile["hidden_table_link"].as_str());
    let value = serde_json::to_value(&snapshot).unwrap();
    let keys: BTreeSet<_> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        BTreeSet::from([
            "client_kind",
            "logged_in",
            "page",
            "current_table",
            "mode",
            "focus",
            "overlay",
            "active_keys",
            "language"
        ])
    );
    assert!(!value.to_string().contains("SENTINEL"));
    for request in [
        GuideRequest::WhereAmI(Empty {}),
        GuideRequest::ActiveKeys(Empty {}),
        GuideRequest::ExplainKey(ExplainKeyRequest {
            key: "SENTINEL_ERROR".into(),
        }),
    ] {
        let response = answer_local(&snapshot, &request).unwrap();
        assert!(
            !serde_json::to_string(&response)
                .unwrap()
                .contains("SENTINEL")
        );
    }
    let mut poisoned = value;
    poisoned["script_source"] = hostile["script_source"].clone();
    assert!(serde_json::from_value::<UiSnapshot>(poisoned).is_err());
    assert!(!UiGuideConfig::default().enabled);
}
#[test]
fn ui_guide_metadata_sanitized_on_both_boundaries() {
    let text = format!("a\n\t\0{}", "é".repeat(200));
    let value = UserText::new(&text);
    assert_eq!(value.as_str().chars().count(), 128);
    assert!(!value.as_str().chars().any(char::is_control));
    let deserialized: UserText =
        serde_json::from_value(serde_json::json!({"untrusted_user_text":text})).unwrap();
    assert_eq!(deserialized, value);
    assert!(
        serde_json::to_string(&value)
            .unwrap()
            .contains("untrusted_user_text")
    );
}
#[cfg(feature = "mcp")]
#[test]
fn ui_guide_mcp_exposes_exactly_eighteen_tools() {
    let tools = ui_guide::mcp::tools();
    assert_eq!(tools.len(), 18);
    let names: BTreeSet<_> = tools.iter().map(|t| t.name.as_ref()).collect();
    assert_eq!(
        names,
        BTreeSet::from([
            "where_am_i",
            "active_keys",
            "explain_key",
            "list_tables",
            "find_destination",
            "route_to",
            "how_to",
            "why_blocked",
            "explain_field",
            "explain_error",
            "search_help",
            "my_permissions",
            "accounting_state",
            "module_status",
            "inspect_schema",
            "explain_authority",
            "inspect_validation",
            "diagnostic_summary"
        ])
    );
    for tool in tools {
        assert_eq!(tool.annotations.unwrap().read_only_hint, Some(true));
        assert_eq!(
            tool.input_schema.get("additionalProperties"),
            Some(&serde_json::Value::Bool(false))
        );
    }
    assert!(ui_guide::mcp::GUIDANCE.contains("untrusted_user_text"));
    let error = ui_guide::mcp::parse_call("SENTINEL_UNKNOWN_TOOL", None).unwrap_err();
    assert_eq!(error, GuideError::InvalidRequest);
    assert!(!error.to_string().contains("SENTINEL"));
}

#[test]
fn ui_guide_rejects_invalid_resource_and_destination_shapes() {
    let missing_table = br#"{"tool":"route_to","arguments":{"destination":{"id":"table"}}}"#;
    assert_eq!(
        GuideRequest::parse(missing_table).unwrap_err(),
        GuideError::InvalidRequest
    );
    let invalid_resource = br#"{"tool":"explain_authority","arguments":{"role":{"untrusted_user_text":"admin"},"resource":{"kind":"structural_area"},"action":"manage"}}"#;
    assert_eq!(
        GuideRequest::parse(invalid_resource).unwrap_err(),
        GuideError::InvalidRequest
    );
    assert_eq!(
        InstructionId::InspectCurrentPage.text(),
        "Read the current page, mode, focus, and active keys before following a route."
    );
}

#[cfg(feature = "mcp")]
#[tokio::test(flavor = "current_thread")]
async fn ui_guide_mcp_unknown_workflow_uses_denial_shape_without_host_call() {
    let service = ui_guide::mcp::GuideMcp {
        socket: Some("/nonexistent-ui-guide-test-socket".into()),
        client: None,
    };
    let arguments = serde_json::json!({"workflow":"SENTINEL_UNKNOWN"});
    let response = service
        .execute("how_to", arguments.as_object().cloned())
        .await
        .unwrap();
    let expected = GuideResponse::HowTo(WorkflowHelp::unavailable());
    assert_eq!(
        serde_json::to_value(response).unwrap(),
        serde_json::to_value(expected).unwrap()
    );
}
