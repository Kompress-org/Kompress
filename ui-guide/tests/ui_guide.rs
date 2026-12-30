use std::collections::BTreeSet;
use ui_guide::{help::*, protocol::*, snapshot::*, types::*};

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

#[test]
fn ui_guide_help_filters_by_requirements_and_folds_accents() {
    assert!(!evaluate(&Requirement::AllOf(vec![]), &|_| true));
    assert!(!evaluate(&Requirement::AnyOf(vec![]), &|_| true));

    let only_auth = |r: &Requirement| matches!(r, Requirement::Authenticated);
    assert!(search_help("modules", only_auth).is_empty());
    assert!(search_help("SENTINEL_HIDDEN", |_| true).is_empty());
    assert!(!search_help("navigation", only_auth).is_empty());
    assert!(!search_help("modules", |_| true).is_empty());
    assert!(!search_help("", only_auth).is_empty());
    assert!(!search_help("účtovníctvo", |_| true).is_empty());
    assert!(!search_help("uzávierka", |_| true).is_empty());
    assert!(!search_help("sklad", |_| true).is_empty());
    assert_eq!(fold("Účtovníctvo"), "uctovnictvo");
}

#[test]
fn ui_guide_protocol_unknown_ids_are_rejected_without_echo() {
    for input in [
        r#"{"tool":"module_status","arguments":{"module":"SENTINEL_LITERAL"}}"#,
        r#"{"tool":"SENTINEL_ERROR","arguments":{}}"#,
        r#"{"tool":"explain_error","arguments":{"key":"server-known-key","SENTINEL_ARGS":"private"}}"#,
        r#"{"tool":"where_am_i","arguments":{},"profile":"SENTINEL_PROFILE"}"#,
    ] {
        let error = GuideRequest::parse(input.as_bytes()).unwrap_err();
        assert_eq!(error, GuideError::InvalidRequest);
        assert!(!serde_json::to_string(&error).unwrap().contains("SENTINEL"));
    }
    assert_eq!(
        GuideRequest::parse(br#"{"tool":"where_am_i","arguments":{}}"#)
            .unwrap()
            .tool_name(),
        "where_am_i"
    );
    assert_eq!(
        GuideRequest::parse(br#"{"tool":"module_status","arguments":{"module":"carry_basic"}}"#)
            .unwrap()
            .tool_name(),
        "module_status"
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
    let binding = |mode, key, action| ModeBinding {
        mode,
        key,
        action,
        description: "",
    };
    let bindings = [
        binding("common", "ctrl+s", "exit"),
        binding("nor", "ctrl+s", "save"),
        binding("nor", "g", "select"),
        binding("common", "g s", "exit"),
        binding("palette", "x", "exit"),
    ];
    let keys = effective_keys(&["nor", "common"], &bindings);
    let of = |key: &str| -> Vec<&ActiveAction> {
        keys.iter()
            .filter(|row| row.keys.iter().any(|k| k == key))
            .map(|row| &row.action)
            .collect()
    };
    assert!(matches!(of("ctrl+s")[..], [ActiveAction::Action(ref id)] if id == "save"));
    assert!(of("g s").is_empty());
    assert!(of("x").is_empty());
    assert_eq!(of("g").len(), 1);
}

fn snapshot() -> UiSnapshot {
    UiSnapshot {
        client_kind: ClientKind::Tui,
        logged_in: true,
        page: "intro".into(),
        current_table: None,
        mode: ModeKind::Normal,
        focus: FocusKind::Button,
        overlay: OverlayKind::None,
        active_keys: vec![ActiveKey {
            keys: vec!["Enter".into()],
            action: ActiveAction::Action("select".into()),
            description: "Select".into(),
        }],
        navigation: vec![NavEntry {
            page: "accounting".into(),
            label: "Accounting".into(),
            section: Some("Data".into()),
            availability: ItemAvailability::Ready,
        }],
        screen_title: None,
        screen_sections: Vec::new(),
        screen_actions: Vec::new(),
        language: Language::English,
    }
}

#[test]
fn ui_guide_snapshot_allowlist_and_hostile_state() {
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
            "navigation",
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
        GuideRequest::Navigation(Empty {}),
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
fn ui_guide_mcp_exposes_exactly_fifteen_tools() {
    let tools = ui_guide::mcp::tools();
    assert_eq!(tools.len(), 15);
    let names: BTreeSet<_> = tools.iter().map(|t| t.name.as_ref()).collect();
    assert_eq!(
        names,
        BTreeSet::from([
            "where_am_i",
            "active_keys",
            "explain_key",
            "navigation",
            "list_tables",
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
fn ui_guide_keeps_template_permissions_separate_from_table_actions() {
    let explain = |kind: &str, action: &str| {
        let request = serde_json::json!({
            "tool": "explain_authority",
            "arguments": {
                "role": { "untrusted_user_text": "accountant" },
                "resource": { "kind": kind },
                "action": action,
            }
        });
        GuideRequest::parse(request.to_string().as_bytes())
    };
    for action in ["create", "edit_own", "delete_own"] {
        assert!(explain("templates", action).is_ok());
        assert_eq!(explain("profile", action).unwrap_err(), GuideError::InvalidRequest);
    }
    for action in ["manage", "read", "insert", "update", "delete"] {
        assert_eq!(explain("templates", action).unwrap_err(), GuideError::InvalidRequest);
    }
}

#[test]
fn ui_guide_rejects_invalid_resource_shapes() {
    let invalid_resource = br#"{"tool":"explain_authority","arguments":{"role":{"untrusted_user_text":"admin"},"resource":{"kind":"structural_area"},"action":"manage"}}"#;
    assert_eq!(
        GuideRequest::parse(invalid_resource).unwrap_err(),
        GuideError::InvalidRequest
    );
    let invalid_module = br#"{"tool":"module_status","arguments":{"module":"BAD-SLUG"}}"#;
    assert_eq!(
        GuideRequest::parse(invalid_module).unwrap_err(),
        GuideError::InvalidRequest
    );
}

#[test]
fn ui_guide_where_am_i_includes_live_screen_context() {
    let mut snap = snapshot();
    snap.page = "accounting".into();
    snap.screen_title = Some("Accounting".into());
    snap.screen_sections = vec![ScreenSection {
        id: "periods".into(),
        label: "Periods".into(),
        active: true,
        availability: Some(ItemAvailability::Ready),
    }];
    snap.screen_actions = vec!["Review and close".into()];
    let response = answer_local(&snap, &GuideRequest::WhereAmI(Empty {})).unwrap();
    let value = serde_json::to_value(&response).unwrap();
    assert_eq!(value["result"]["title"], "Accounting");
    assert_eq!(value["result"]["sections"][0]["id"], "periods");
    assert_eq!(value["result"]["sections"][0]["active"], true);
    assert_eq!(value["result"]["actions"][0], "Review and close");
}
