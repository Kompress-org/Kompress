//! One chat turn of the in-app helper: the model asks, the guide answers, in-process.
//! Tool failures reach the model only as `ui_guide`'s static explanations.
use super::config::AiHelperConfig;
use super::providers::{self, ProviderMessage, ToolChoice};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use ui_guide::GuideHost;
use ui_guide::protocol::{Empty, GuideError, GuideRequest};
use ui_guide::snapshot::{UiSnapshot, answer_local};
use ui_guide::tools::{self, ToolSpec};
use ui_guide::types::Language;

const MAX_HISTORY: usize = 20;
const MAX_FALLBACK_TOOL_LOG_BYTES: usize = 24 * 1024;
const NOT_OFFERED: &str =
    "unknown_tool: this tool is not available here. Use only the tools listed.";
const NO_ANSWER: &str = "I could not finish the answer. Please ask again, more specifically.";
const WRAP_UP_INSTRUCTION: &str = "You have reached the tool call limit for this turn. Do not call any more tools. Answer the user directly now using only the tool results already gathered above.";
const KEYBINDING_GUIDANCE: &str = "Keybinding rules: only suggest keyboard shortcuts that appear in the active keybindings below (or returned by active_keys / explain_key), and only for the exact action they are bound to. When `toggle_sidebar` is bound, it only shows or hides the sidebar panel — it never opens a page itself. When `picker_toggle` is in active keybindings, prefer it as the fastest way to jump straight to a table. When directing the user to another screen, use the exact label from client navigation below (or `navigation`), and if an item is `needs_setup` or `no_access`, explain why it is hidden.";
const STYLE_GUIDANCE: &str = "Be concise. Answer directly in a few short sentences or a brief numbered list (3-5 steps max). Skip background notes, caveats, and follow-up offers unless they directly block what the user asked.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnOutput {
    pub reply: String,
    pub tools: Vec<ToolTrace>,
    /// False when the model produced no text and `reply` is the static fallback.
    pub answered: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatRole {
    User,
    Assistant,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: ChatRole,
    pub content: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolTrace {
    pub name: String,
    pub ok: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChatStreamEvent {
    TextDelta {
        delta: String,
    },
    ToolStarted {
        name: String,
    },
    ToolFinished {
        name: String,
        ok: bool,
    },
    Done {
        reply: String,
        tools: Vec<ToolTrace>,
    },
    Error {
        message: String,
    },
}

/// No `Debug`: it holds the API key.
#[derive(Clone)]
pub struct TurnRequest {
    pub config: AiHelperConfig,
    pub api_key: Option<String>,
    pub language: Language,
    pub history: Vec<ChatMessage>,
    pub user_message: String,
}

/// Runs one turn. Every outcome is also emitted: `Done` on success, `Error` on failure.
pub async fn run_turn<F>(
    host: Arc<dyn GuideHost>,
    snapshot: Option<UiSnapshot>,
    request: TurnRequest,
    mut emit: F,
) -> Result<TurnOutput, String>
where
    F: FnMut(ChatStreamEvent) + Send,
{
    let result = turn(host, snapshot, request, &mut emit).await;
    if let Err(message) = &result {
        emit(ChatStreamEvent::Error {
            message: message.clone(),
        });
    }
    result
}

async fn turn<F>(
    host: Arc<dyn GuideHost>,
    snapshot: Option<UiSnapshot>,
    request: TurnRequest,
    emit: &mut F,
) -> Result<TurnOutput, String>
where
    F: FnMut(ChatStreamEvent) + Send,
{
    let TurnRequest {
        config,
        api_key,
        language,
        history,
        user_message,
    } = request;
    let api_key = api_key
        .as_deref()
        .map(str::trim)
        .filter(|key| !key.is_empty());
    providers::ensure_ready(&config, api_key)?;
    let user_message = user_message.trim();
    if user_message.is_empty() {
        return Err("Type a question first.".to_string());
    }
    let system = system_prompt(language, snapshot.as_ref());
    let tools = select_tools(config.include_admin_tools);
    let mut messages = provider_history(&history);
    messages.push(ProviderMessage::User(user_message.to_string()));
    let mut traces = Vec::new();
    let mut tool_log: Vec<(String, bool, String)> = Vec::new();
    let mut streamed_before = false;

    for _ in 0..config.clamped_max_tool_rounds() {
        let mut need_separator = streamed_before;
        let output = providers::stream_turn(
            &config,
            api_key,
            &system,
            &messages,
            &tools,
            ToolChoice::Auto,
            |delta| {
                if need_separator {
                    emit(ChatStreamEvent::TextDelta {
                        delta: "\n\n".to_string(),
                    });
                    need_separator = false;
                }
                streamed_before = true;
                emit(ChatStreamEvent::TextDelta {
                    delta: delta.to_string(),
                })
            },
        )
        .await?;
        if output.tool_calls.is_empty() {
            if !output.text.trim().is_empty() || tool_log.is_empty() {
                return Ok(finish(output.text, traces, emit));
            }
            // The model stopped calling tools but returned no user-facing text after
            // gathering tool results (e.g. reasoning-only turn): ask once without tools.
            let wrap_up_system = format!("{system}\n\n{WRAP_UP_INSTRUCTION}");
            let fallback = tool_free_wrap_up(
                &config,
                api_key,
                &wrap_up_system,
                &history,
                user_message,
                &tool_log,
                &mut streamed_before,
                emit,
            )
            .await?;
            return Ok(finish(fallback.text, traces, emit));
        }
        let calls = output.tool_calls.clone();
        messages.push(ProviderMessage::Assistant {
            text: output.text,
            tool_calls: output.tool_calls,
            reasoning_content: output.reasoning_content,
        });
        for call in calls {
            emit(ChatStreamEvent::ToolStarted {
                name: call.name.clone(),
            });
            let (content, ok) = if tools.iter().any(|tool| tool.name == call.name) {
                match tools::call_host(&*host, &call.name, call.arguments).await {
                    Ok(response) => match serde_json::to_string(&response) {
                        Ok(json) => (json, true),
                        Err(_) => (
                            tools::explain_in_process(GuideError::Internal).to_string(),
                            false,
                        ),
                    },
                    Err(error) => (tools::explain_in_process(error).to_string(), false),
                }
            } else {
                (NOT_OFFERED.to_string(), false)
            };
            traces.push(ToolTrace {
                name: call.name.clone(),
                ok,
            });
            tool_log.push((call.name.clone(), ok, content.clone()));
            emit(ChatStreamEvent::ToolFinished {
                name: call.name.clone(),
                ok,
            });
            messages.push(ProviderMessage::ToolResult {
                call_id: call.id,
                name: call.name,
                content,
                is_error: !ok,
            });
        }
    }

    // Out of rounds: one last answer from what the tools returned, with no more calls.
    // The tools stay declared because the conversation already holds their calls.
    let wrap_up_system = format!("{system}\n\n{WRAP_UP_INSTRUCTION}");
    let mut need_separator = streamed_before;
    let output = providers::stream_turn(
        &config,
        api_key,
        &wrap_up_system,
        &messages,
        &tools,
        ToolChoice::None,
        |delta| {
            if need_separator {
                emit(ChatStreamEvent::TextDelta {
                    delta: "\n\n".to_string(),
                });
                need_separator = false;
            }
            streamed_before = true;
            emit(ChatStreamEvent::TextDelta {
                delta: delta.to_string(),
            })
        },
    )
    .await?;
    if !output.text.trim().is_empty() {
        return Ok(finish(output.text, traces, emit));
    }
    // Some OpenAI-compatible gateways (such as Z.AI / GLM) ignore `tool_choice: "none"`
    // and emit another tool call with empty content. Retry once with no tools declared
    // and the collected results flattened into plain messages so a text answer is forced.
    let fallback = tool_free_wrap_up(
        &config,
        api_key,
        &wrap_up_system,
        &history,
        user_message,
        &tool_log,
        &mut streamed_before,
        emit,
    )
    .await?;
    Ok(finish(fallback.text, traces, emit))
}

#[allow(clippy::too_many_arguments)]
async fn tool_free_wrap_up<F>(
    config: &AiHelperConfig,
    api_key: Option<&str>,
    wrap_up_system: &str,
    history: &[ChatMessage],
    user_message: &str,
    tool_log: &[(String, bool, String)],
    streamed_before: &mut bool,
    emit: &mut F,
) -> Result<providers::ProviderTurnOutput, String>
where
    F: FnMut(ChatStreamEvent) + Send,
{
    let fallback_msgs = fallback_messages(history, user_message, tool_log);
    let mut need_separator = *streamed_before;
    providers::stream_turn(
        config,
        api_key,
        wrap_up_system,
        &fallback_msgs,
        &[],
        ToolChoice::Auto,
        |delta| {
            if need_separator {
                emit(ChatStreamEvent::TextDelta {
                    delta: "\n\n".to_string(),
                });
                need_separator = false;
            }
            *streamed_before = true;
            emit(ChatStreamEvent::TextDelta {
                delta: delta.to_string(),
            })
        },
    )
    .await
}

fn fallback_messages(
    history: &[ChatMessage],
    user_message: &str,
    tool_log: &[(String, bool, String)],
) -> Vec<ProviderMessage> {
    let mut messages = provider_history(history);
    let mut combined = String::from(user_message);
    if !tool_log.is_empty() {
        combined.push_str(
            "\n\nGuide tool results already collected for this turn (tools are disabled; answer directly from these):",
        );
        let mut budget = MAX_FALLBACK_TOOL_LOG_BYTES;
        for (name, ok, content) in tool_log {
            if budget == 0 {
                break;
            }
            let status = if *ok { "ok" } else { "error" };
            let prefix = format!("\n- {name} ({status}): ");
            if prefix.len() >= budget {
                break;
            }
            budget -= prefix.len();
            combined.push_str(&prefix);
            if content.len() <= budget {
                combined.push_str(content);
                budget -= content.len();
            } else {
                let mut end = budget;
                while end > 0 && !content.is_char_boundary(end) {
                    end -= 1;
                }
                combined.push_str(&content[..end]);
                combined.push('…');
                break;
            }
        }
    }
    messages.push(ProviderMessage::User(combined));
    messages
}

fn finish<F>(reply: String, traces: Vec<ToolTrace>, emit: &mut F) -> TurnOutput
where
    F: FnMut(ChatStreamEvent),
{
    let answered = !reply.trim().is_empty();
    let reply = if answered {
        reply
    } else {
        NO_ANSWER.to_string()
    };
    emit(ChatStreamEvent::Done {
        reply: reply.clone(),
        tools: traces.clone(),
    });
    TurnOutput {
        reply,
        tools: traces,
        answered,
    }
}

fn language_instruction(language: Language) -> &'static str {
    match language {
        Language::English => {
            "Answer in English. If the user writes in another language, such as Hungarian, answer in theirs."
        }
        Language::Slovak => {
            "Answer in Slovak. If the user writes in another language, such as Hungarian, answer in theirs."
        }
        Language::Czech => {
            "Answer in Czech. If the user writes in another language, such as Hungarian, answer in theirs."
        }
    }
}

fn system_prompt(language: Language, snapshot: Option<&UiSnapshot>) -> String {
    let mut prompt = String::from(tools::GUIDANCE);
    prompt.push_str("\n\n");
    prompt.push_str(KEYBINDING_GUIDANCE);
    prompt.push_str("\n\n");
    prompt.push_str(STYLE_GUIDANCE);
    prompt.push_str("\n\n");
    prompt.push_str(language_instruction(language));
    let location = snapshot
        .and_then(|snapshot| answer_local(snapshot, &GuideRequest::WhereAmI(Empty {})))
        .and_then(|location| serde_json::to_string(&location).ok());
    if let Some(location) = location {
        prompt.push_str("\n\nCurrent screen context (already fetched from where_am_i): ");
        prompt.push_str(&location);
    }
    let keys = snapshot
        .and_then(|snapshot| answer_local(snapshot, &GuideRequest::ActiveKeys(Empty {})))
        .and_then(|keys| serde_json::to_string(&keys).ok());
    if let Some(keys) = keys {
        prompt.push_str("\n\nActive keybindings on this screen (already fetched from active_keys): ");
        prompt.push_str(&keys);
    }
    let navigation = snapshot
        .filter(|snapshot| !snapshot.navigation.is_empty())
        .and_then(|snapshot| answer_local(snapshot, &GuideRequest::Navigation(Empty {})))
        .and_then(|navigation| serde_json::to_string(&navigation).ok());
    if let Some(navigation) = navigation {
        prompt.push_str("\n\nClient navigation (already fetched from navigation): ");
        prompt.push_str(&navigation);
    }
    prompt
}

fn select_tools(include_admin_tools: bool) -> Vec<ToolSpec> {
    tools::tool_specs()
        .into_iter()
        .filter(|tool| include_admin_tools || !tool.admin_only)
        .collect()
}

/// The last messages only, starting with the user's, so every provider accepts them.
fn provider_history(history: &[ChatMessage]) -> Vec<ProviderMessage> {
    let recent = &history[history.len().saturating_sub(MAX_HISTORY)..];
    recent
        .iter()
        .skip_while(|message| message.role != ChatRole::User)
        .filter(|message| !message.content.trim().is_empty())
        .map(|message| match message.role {
            ChatRole::User => ProviderMessage::User(message.content.clone()),
            ChatRole::Assistant => ProviderMessage::Assistant {
                text: message.content.clone(),
                tool_calls: Vec::new(),
                reasoning_content: None,
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_helper::config::AiProviderKind;
    use crate::ai_helper::providers::tests::serve;
    use serde_json::{Value, json};
    use std::sync::Mutex;
    use ui_guide::GuideFuture;
    use ui_guide::types::{ClientKind, FocusKind, ModeKind, OverlayKind};

    fn snapshot() -> UiSnapshot {
        UiSnapshot {
            client_kind: ClientKind::Gui,
            logged_in: true,
            page: "accounting".into(),
            current_table: None,
            mode: ModeKind::General,
            focus: FocusKind::None,
            overlay: OverlayKind::None,
            active_keys: Vec::new(),
            navigation: Vec::new(),
            screen_title: None,
            screen_sections: Vec::new(),
            screen_actions: Vec::new(),
            language: Language::Slovak,
        }
    }

    /// Answers local tools from a fixed snapshot and denies the rest.
    struct MockHost {
        snapshot: UiSnapshot,
        seen: Mutex<Vec<String>>,
    }

    impl GuideHost for MockHost {
        fn handle(&self, request: GuideRequest) -> GuideFuture<'_> {
            Box::pin(async move {
                let tool = serde_json::to_value(&request).unwrap()["tool"]
                    .as_str()
                    .unwrap()
                    .to_string();
                self.seen.lock().unwrap().push(tool);
                answer_local(&self.snapshot, &request).ok_or(GuideError::Denied)
            })
        }
    }

    fn host() -> Arc<MockHost> {
        Arc::new(MockHost {
            snapshot: snapshot(),
            seen: Mutex::new(Vec::new()),
        })
    }

    fn sse(chunks: &[Value]) -> String {
        let mut body: String = chunks
            .iter()
            .map(|chunk| format!("data: {chunk}\n\n"))
            .collect();
        body.push_str("data: [DONE]\n\n");
        body
    }

    fn tool_calls(calls: &[(&str, &str)]) -> String {
        let calls: Vec<Value> = calls
            .iter()
            .enumerate()
            .map(|(index, (id, name))| {
                json!({"index": index, "id": id, "function": {"name": name, "arguments": "{}"}})
            })
            .collect();
        sse(&[json!({"choices": [{"delta": {"tool_calls": calls}}]})])
    }

    fn text(parts: &[&str]) -> String {
        let chunks: Vec<Value> = parts
            .iter()
            .map(|part| json!({"choices": [{"delta": {"content": part}}]}))
            .collect();
        sse(&chunks)
    }

    fn request(base_url: String, max_tool_rounds: u8) -> TurnRequest {
        TurnRequest {
            config: AiHelperConfig {
                enabled: true,
                provider: AiProviderKind::CustomOpenAi,
                base_url,
                model: "test-model".into(),
                include_admin_tools: false,
                max_tool_rounds,
            },
            api_key: None,
            language: Language::Slovak,
            history: vec![
                ChatMessage {
                    role: ChatRole::Assistant,
                    content: "dropped: before the first question".into(),
                },
                ChatMessage {
                    role: ChatRole::User,
                    content: "Ahoj".into(),
                },
                ChatMessage {
                    role: ChatRole::Assistant,
                    content: "Dobrý deň".into(),
                },
            ],
            user_message: "Kde som?".into(),
        }
    }

    const STREAM: &str = "text/event-stream";

    #[tokio::test]
    async fn tool_calls_run_on_the_host_and_the_answer_follows() {
        let (base_url, seen) = serve(vec![
            (
                200,
                STREAM,
                sse(&[
                    json!({"choices": [{"delta": {"reasoning_content": "Skontrolujem obrazovku."}}]}),
                    json!({"choices": [{"delta": {"tool_calls": [
                        {"index": 0, "id": "c1", "function": {"name": "where_am_i", "arguments": "{}"}},
                        {"index": 1, "id": "c2", "function": {"name": "list_tables", "arguments": "{}"}}
                    ]}}]}),
                ]),
            ),
            (200, STREAM, text(&["Si v ", "účtovníctve."])),
        ]);
        let host = host();
        let mut events = Vec::new();
        let output = run_turn(
            host.clone(),
            Some(snapshot()),
            request(base_url, 6),
            |event| events.push(event),
        )
        .await
        .unwrap();

        assert!(output.answered);
        assert_eq!(output.reply, "Si v účtovníctve.");
        assert_eq!(
            output.tools,
            [
                ToolTrace {
                    name: "where_am_i".into(),
                    ok: true
                },
                ToolTrace {
                    name: "list_tables".into(),
                    ok: false
                },
            ]
        );
        assert_eq!(*host.seen.lock().unwrap(), ["where_am_i", "list_tables"]);
        assert_eq!(
            events[..4],
            [
                ChatStreamEvent::ToolStarted {
                    name: "where_am_i".into()
                },
                ChatStreamEvent::ToolFinished {
                    name: "where_am_i".into(),
                    ok: true
                },
                ChatStreamEvent::ToolStarted {
                    name: "list_tables".into()
                },
                ChatStreamEvent::ToolFinished {
                    name: "list_tables".into(),
                    ok: false
                },
            ]
        );
        assert_eq!(
            events[4],
            ChatStreamEvent::TextDelta {
                delta: "Si v ".into()
            }
        );
        assert!(
            matches!(events.last(), Some(ChatStreamEvent::Done { reply, .. }) if reply == "Si v účtovníctve.")
        );

        let requests = seen.lock().unwrap().clone();
        assert_eq!(requests.len(), 2);
        let second: Value = serde_json::from_str(&requests[1].1).unwrap();
        let messages = second["messages"].as_array().unwrap();
        // system, history from the first question on, the question, the calls, two results.
        assert_eq!(messages[1]["content"], "Ahoj");
        assert_eq!(messages[3]["content"], "Kde som?");
        assert_eq!(messages[4]["reasoning_content"], "Skontrolujem obrazovku.");
        assert_eq!(messages[4]["tool_calls"][1]["id"], "c2");
        assert_eq!(messages[5]["tool_call_id"], "c1");
        assert!(
            messages[5]["content"]
                .as_str()
                .unwrap()
                .contains("accounting")
        );
        assert_eq!(messages[6]["tool_call_id"], "c2");
        assert_eq!(
            messages[6]["content"],
            tools::explain_in_process(GuideError::Denied)
        );
        assert!(second.get("tool_choice").is_none());
    }

    #[tokio::test]
    async fn out_of_rounds_ends_with_an_answer_without_tools() {
        let (base_url, seen) = serve(vec![
            (200, STREAM, tool_calls(&[("c1", "where_am_i")])),
            (200, STREAM, text(&["Hotovo."])),
        ]);
        let output = run_turn(host(), None, request(base_url, 1), |_| {})
            .await
            .unwrap();
        assert!(output.answered);
        assert_eq!(output.reply, "Hotovo.");
        assert_eq!(output.tools.len(), 1);
        let requests = seen.lock().unwrap().clone();
        let last: Value = serde_json::from_str(&requests[1].1).unwrap();
        assert_eq!(last["tool_choice"], "none");
        assert!(
            last["messages"][0]["content"]
                .as_str()
                .unwrap()
                .contains("Do not call any more tools")
        );
    }

    #[tokio::test]
    async fn ignored_tool_choice_none_recovers_with_tool_free_retry() {
        // Provider ignores `tool_choice: "none"` on round 2 and returns another tool call
        // with empty text (like Z.AI / GLM). The agent retries without `tools` and gets text.
        let (base_url, seen) = serve(vec![
            (200, STREAM, tool_calls(&[("c1", "where_am_i")])),
            (200, STREAM, tool_calls(&[("c2", "active_keys")])),
            (200, STREAM, text(&["Si na stránke Účtovníctvo."])),
        ]);
        let output = run_turn(host(), None, request(base_url, 1), |_| {})
            .await
            .unwrap();
        assert!(output.answered);
        assert_eq!(output.reply, "Si na stránke Účtovníctvo.");
        assert_eq!(output.tools.len(), 1);
        let requests = seen.lock().unwrap().clone();
        assert_eq!(requests.len(), 3);
        let fallback: Value = serde_json::from_str(&requests[2].1).unwrap();
        assert!(fallback.get("tools").is_none());
        assert!(fallback.get("tool_choice").is_none());
        let last_msg = fallback["messages"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()["content"]
            .as_str()
            .unwrap();
        assert!(last_msg.contains("where_am_i"));
        assert!(last_msg.contains("accounting"));
    }

    #[tokio::test]
    async fn empty_reply_marks_turn_unanswered() {
        let (base_url, _) = serve(vec![(200, STREAM, sse(&[]))]);
        let output = run_turn(host(), None, request(base_url, 1), |_| {})
            .await
            .unwrap();
        assert!(!output.answered);
        assert_eq!(output.reply, NO_ANSWER);
    }

    #[tokio::test]
    async fn tools_not_offered_are_not_run() {
        let (base_url, _) = serve(vec![
            (200, STREAM, tool_calls(&[("c1", "inspect_schema")])),
            (200, STREAM, text(&["Nemôžem."])),
        ]);
        let host = host();
        let output = run_turn(host.clone(), None, request(base_url, 6), |_| {})
            .await
            .unwrap();
        assert!(!output.tools[0].ok);
        assert!(host.seen.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_missing_key_is_an_error_event() {
        let mut request = request("http://127.0.0.1:9/v1".into(), 6);
        request.config.provider = AiProviderKind::OpenAi;
        let mut events = Vec::new();
        let result = run_turn(host(), None, request, |event| events.push(event)).await;
        assert!(result.is_err());
        assert!(matches!(events[..], [ChatStreamEvent::Error { .. }]));
    }

    #[test]
    fn the_screen_is_known_before_any_tool_call() {
        let mut snap = snapshot();
        snap.active_keys.push(ui_guide::snapshot::ActiveKey {
            keys: vec!["space+f".into()],
            action: ui_guide::snapshot::ActiveAction::Action("picker_toggle".into()),
            description: "picker toggle".into(),
        });
        snap.navigation.push(ui_guide::snapshot::NavEntry {
            page: "accounting".into(),
            label: "Účtovníctvo".into(),
            section: Some("Dáta".into()),
            availability: ui_guide::types::ItemAvailability::Ready,
        });
        snap.screen_title = Some("Účtovníctvo".into());
        snap.screen_sections.push(ui_guide::snapshot::ScreenSection {
            id: "periods".into(),
            label: "Obdobia".into(),
            active: true,
            availability: Some(ui_guide::types::ItemAvailability::Ready),
        });
        let prompt = system_prompt(Language::Slovak, Some(&snap));
        assert!(prompt.starts_with(tools::GUIDANCE));
        assert!(prompt.contains("toggle_sidebar"));
        assert!(prompt.contains("Be concise."));
        assert!(prompt.contains("Answer in Slovak"));
        let (_, context) = prompt
            .split_once("Current screen context (already fetched from where_am_i): ")
            .unwrap();
        let location: Value = serde_json::from_str(context.lines().next().unwrap()).unwrap();
        assert_eq!(location["result"]["page"], "accounting");
        assert_eq!(location["result"]["title"], "Účtovníctvo");
        assert_eq!(location["result"]["sections"][0]["id"], "periods");
        let (_, active) = prompt
            .split_once("Active keybindings on this screen (already fetched from active_keys): ")
            .unwrap();
        let keys: Value = serde_json::from_str(active.lines().next().unwrap()).unwrap();
        assert_eq!(keys["result"]["active_keys"][0]["keys"][0], "space+f");
        let (_, nav) = prompt
            .split_once("Client navigation (already fetched from navigation): ")
            .unwrap();
        let navigation: Value = serde_json::from_str(nav.lines().next().unwrap()).unwrap();
        assert_eq!(navigation["result"]["items"][0]["label"], "Účtovníctvo");
        assert!(!system_prompt(Language::Czech, None).contains("Current screen context"));
        assert!(!system_prompt(Language::Czech, None).contains("Active keybindings on this screen"));
        assert!(!system_prompt(Language::Czech, None).contains("Client navigation"));
    }

    #[test]
    fn admin_tools_only_when_asked() {
        let names = |admin| -> Vec<&'static str> {
            select_tools(admin).iter().map(|tool| tool.name).collect()
        };
        assert!(!names(false).contains(&"inspect_schema"));
        assert!(names(false).contains(&"where_am_i"));
        assert!(names(true).contains(&"inspect_schema"));
        assert_eq!(names(true).len(), tools::tool_specs().len());
    }

    #[test]
    fn history_is_bounded_and_starts_with_the_user() {
        let history: Vec<ChatMessage> = (0..30)
            .map(|index| ChatMessage {
                role: if index % 2 == 0 {
                    ChatRole::User
                } else {
                    ChatRole::Assistant
                },
                content: format!("m{index}"),
            })
            .collect();
        let messages = provider_history(&history);
        assert_eq!(messages.len(), MAX_HISTORY);
        assert_eq!(messages[0], ProviderMessage::User("m10".into()));
        let odd = &history[1..21];
        let messages = provider_history(odd);
        assert!(matches!(messages[0], ProviderMessage::User(_)));
        assert_eq!(messages.len(), MAX_HISTORY - 1);
    }
}
