//! The running client's side of the UI guide, shared by the TUI and the GUI.
//!
//! This is the only place that holds both the session and a guide request. It answers
//! local tools from the published snapshot and forwards the rest to `UiAssistance`.
//! Responses are the typed allowlist from `ui_guide`, and every failure becomes a bare
//! `GuideError`: a server's status text can carry row data, so it stops here.
use common::proto::komp_ac::ui_assistance::{self as p, ui_assistance_client::UiAssistanceClient};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tonic::transport::Channel;
use ui_guide::catalog::data::{PALETTE_BUTTON, gui_entry};
use ui_guide::catalog::{GuiLabel, GuiOpen, Step, StepKind};
use ui_guide::protocol::*;
use ui_guide::snapshot::{ActiveAction, UiGuideConfig, UiSnapshot, answer_local};
use ui_guide::types::{
    ActionId, ClientKind, FluentKey, InstructionId, ModeKind, OverlayKind, PageKind,
};
use ui_guide::{GuideFuture, GuideHost};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(8);

/// What the guide may use to reach the server as this user. Never leaves this module.
#[derive(Clone)]
pub struct GuideSession {
    pub channel: Channel,
    pub token: String,
    pub profile: Option<String>,
}

#[derive(Clone, Default)]
struct Published {
    snapshot: Option<UiSnapshot>,
    session: Option<GuideSession>,
    action_keys: Vec<ActionKeys>,
    commands: Vec<CommandWords>,
}

/// The client publishes its current state here, and the socket reads it.
#[derive(Clone, Default)]
pub struct GuidePublisher(Arc<RwLock<Published>>);

impl GuidePublisher {
    pub fn set_action_keys(&self, action_keys: Vec<ActionKeys>) {
        if let Ok(mut published) = self.0.write() {
            published.action_keys = action_keys;
        }
    }

    pub fn set_commands(&self, commands: Vec<CommandWords>) {
        if let Ok(mut published) = self.0.write() {
            published.commands = commands;
        }
    }

    pub fn publish(&self, snapshot: UiSnapshot, session: Option<GuideSession>) {
        if let Ok(mut published) = self.0.write() {
            published.snapshot = Some(snapshot);
            published.session = session;
        }
    }

    fn read(&self) -> Result<Published, GuideError> {
        let published = self.0.read().map_err(|_| GuideError::Internal)?;
        if published.snapshot.is_none() {
            return Err(GuideError::Unavailable);
        }
        Ok(published.clone())
    }
}

/// Opens the private socket when the user enabled it. The returned guard closes it.
pub fn start(config: &UiGuideConfig, client: ClientKind, publisher: GuidePublisher) -> GuideTask {
    if !config.enabled {
        return GuideTask(None);
    }
    let config = config.clone();
    let host = Arc::new(Host { publisher });
    GuideTask(Some(tokio::spawn(async move {
        if let Err(error) = ui_guide::host::serve_enabled(&config, client, host).await {
            tracing::warn!(kind = ?error.kind(), "UI guide socket stopped");
        }
    })))
}

pub struct GuideTask(Option<tokio::task::JoinHandle<()>>);

impl Drop for GuideTask {
    fn drop(&mut self) {
        if let Some(task) = self.0.take() {
            task.abort();
        }
    }
}

struct Host {
    publisher: GuidePublisher,
}

impl GuideHost for Host {
    fn handle(&self, request: GuideRequest) -> GuideFuture<'_> {
        Box::pin(async move {
            let published = self.publisher.read()?;
            let snapshot = published.snapshot.ok_or(GuideError::Unavailable)?;
            if let Some(response) = answer_local(&snapshot, &request) {
                return Ok(response);
            }
            // Asking about the last error needs no server when there is none.
            if let GuideRequest::ExplainError(ExplainErrorRequest { key: ErrorKey::Last }) =
                &request
                && snapshot.last_error_key.is_none()
            {
                return Ok(GuideResponse::ExplainError(ErrorExplanation {
                    known: false,
                    template: None,
                }));
            }
            let session = published.session.ok_or(GuideError::Unavailable)?;
            let mut response = forward(&session, &snapshot, request).await?;
            attach_keys(&mut response, &published.action_keys, &published.commands, &snapshot);
            Ok(response)
        })
    }
}

/// The steps are walked from where the user is now. While typing or inside a list the
/// listed keys would type text or do nothing, so getting out has to come first.
fn leave_first(snapshot: &UiSnapshot) -> Option<Step> {
    let step = |kind, keys| Step {
        kind,
        keys,
        open: None,
        typed: Vec::new(),
    };
    if snapshot.overlay == OverlayKind::Dialog {
        return Some(step(
            StepKind::instruction(InstructionId::AnswerDialog),
            Vec::new(),
        ));
    }
    let stuck = matches!(snapshot.overlay, OverlayKind::Picker | OverlayKind::Palette)
        || matches!(
            snapshot.mode,
            ModeKind::Insert | ModeKind::Select | ModeKind::Command | ModeKind::Picker | ModeKind::Palette
        );
    if !stuck {
        return None;
    }
    let keys = snapshot
        .active_keys
        .iter()
        .find(|key| matches!(key.action, ActiveAction::Action(ActionId::Exit)))
        .map(|key| key.keys.clone())
        .unwrap_or_default();
    Some(step(StepKind::Action(ActionId::Exit), keys))
}

/// The server names actions and routes. Only this client knows which keys the user gave
/// them, what the screen says in their language, and which keys work on this page.
fn attach_keys(
    response: &mut GuideResponse,
    known: &[ActionKeys],
    commands: &[CommandWords],
    snapshot: &UiSnapshot,
) {
    let steps = match response {
        GuideResponse::RouteTo(route) => &mut route.steps,
        GuideResponse::HowTo(help) => &mut help.steps,
        _ => return,
    };
    let keys_of = |action: ActionId| {
        known
            .iter()
            .find(|entry| entry.action == action)
            .map(|entry| entry.keys.clone())
            .unwrap_or_default()
    };
    for step in steps.iter_mut() {
        match &step.kind {
            StepKind::Action(action) => step.keys = keys_of(*action),
            StepKind::Nav(route) => {
                let entry = gui_entry(*route);
                let text = |label: Option<GuiLabel>| {
                    label.map(|label| label.labels.get(snapshot.language).to_string())
                };
                // On a record page this key opens the record's own command bar instead.
                let palette_keys = if snapshot.page == PageKind::TableForm {
                    Vec::new()
                } else {
                    keys_of(ActionId::EnterCommandMode)
                };
                step.open = Some(GuiOpen {
                    sidebar_group: text(entry.sidebar_group),
                    sidebar_label: text(entry.sidebar),
                    sidebar_keys: keys_of(ActionId::ToggleSidebar),
                    palette_label: text(entry.palette),
                    palette_keys,
                    palette_button: text(Some(PALETTE_BUTTON)),
                    button_label: text(entry.button),
                });
            }
            StepKind::Command(alias) => {
                step.keys = keys_of(ActionId::EnterCommandMode);
                step.typed = commands
                    .iter()
                    .find(|entry| entry.alias == *alias)
                    .map(|entry| entry.words.clone())
                    .unwrap_or_default();
            }
            StepKind::Instruction { id, .. } if id.moves_focus() => {
                step.keys = keys_of(ActionId::NavDown);
            }
            StepKind::Instruction { .. } => {}
        }
    }
    if !steps.is_empty()
        && let Some(first) = leave_first(snapshot)
    {
        steps.insert(0, first);
    }
}

fn outcome(status: tonic::Status) -> GuideError {
    match status.code() {
        tonic::Code::PermissionDenied => GuideError::Denied,
        tonic::Code::InvalidArgument => GuideError::InvalidRequest,
        tonic::Code::FailedPrecondition => GuideError::NotReachable,
        tonic::Code::Unavailable | tonic::Code::Unauthenticated | tonic::Code::DeadlineExceeded => {
            GuideError::Unavailable
        }
        _ => GuideError::Internal,
    }
}

fn read<T, U: TryFrom<T>>(response: tonic::Response<T>) -> Result<U, GuideError> {
    U::try_from(response.into_inner()).map_err(|_| GuideError::Internal)
}

/// The model only says what it wants. Where the user is comes from the snapshot, and
/// the profile comes from the session: neither is the model's to choose.
async fn forward(
    session: &GuideSession,
    snapshot: &UiSnapshot,
    request: GuideRequest,
) -> Result<GuideResponse, GuideError> {
    let mut client = UiAssistanceClient::new(session.channel.clone());
    let profile = session.profile.clone().unwrap_or_default();
    let kind = p::ClientKind::from(snapshot.client_kind) as i32;
    let table = snapshot.current_table.clone().map(p::UserText::from);
    macro_rules! call {
        ($method:ident, $message:expr, $variant:ident) => {{
            let request = authorized(session, $message)?;
            GuideResponse::$variant(read(client.$method(request).await.map_err(outcome)?)?)
        }};
    }
    Ok(match request {
        GuideRequest::WhereAmI(_) | GuideRequest::ActiveKeys(_) | GuideRequest::ExplainKey(_) => {
            return Err(GuideError::Internal);
        }
        GuideRequest::ListTables(_) => {
            call!(list_tables, p::ListTablesRequest { profile }, ListTables)
        }
        GuideRequest::FindDestination(request) => call!(
            find_destination,
            p::FindDestinationRequest {
                profile,
                query: request.query,
                client_kind: kind,
            },
            FindDestination
        ),
        GuideRequest::RouteTo(request) => call!(
            route_to,
            p::RouteToRequest {
                profile,
                destination: Some(request.destination.into()),
                from: p::PageKind::from(snapshot.page) as i32,
                client_kind: kind,
                from_table: table,
            },
            RouteTo
        ),
        GuideRequest::HowTo(request) => call!(
            how_to,
            p::HowToRequest {
                profile,
                workflow: p::WorkflowId::from(request.workflow) as i32,
                client_kind: kind,
                table,
            },
            HowTo
        ),
        GuideRequest::WhyBlocked(request) => call!(
            why_blocked,
            p::WhyBlockedRequest {
                profile,
                target: Some(request.target.into()),
                table,
            },
            WhyBlocked
        ),
        GuideRequest::ExplainField(request) => call!(
            explain_field,
            p::ExplainFieldRequest {
                profile,
                table: Some(request.table.into()),
                column: Some(request.column.into()),
            },
            ExplainField
        ),
        GuideRequest::ExplainError(request) => {
            let key = match request.key {
                ErrorKey::Key(key) => key,
                ErrorKey::Last => last_error(snapshot)?,
            };
            call!(
                explain_error,
                p::ExplainErrorRequest {
                    profile,
                    key: key.as_str().to_string(),
                },
                ExplainError
            )
        }
        GuideRequest::SearchHelp(request) => call!(
            search_help,
            p::SearchHelpRequest {
                profile,
                query: request.query,
            },
            SearchHelp
        ),
        GuideRequest::MyPermissions(_) => call!(
            my_permissions,
            p::MyPermissionsRequest { profile },
            MyPermissions
        ),
        GuideRequest::AccountingState(_) => call!(
            accounting_state,
            p::AccountingStateRequest { profile },
            AccountingState
        ),
        GuideRequest::ModuleStatus(request) => call!(
            module_status,
            p::ModuleStatusRequest {
                profile,
                module: request.module.map(|id| p::ModuleId::from(id) as i32),
            },
            ModuleStatus
        ),
        GuideRequest::InspectSchema(request) => call!(
            inspect_schema,
            p::InspectSchemaRequest {
                profile,
                table: Some(request.table.into()),
            },
            InspectSchema
        ),
        GuideRequest::ExplainAuthority(request) => call!(
            explain_authority,
            p::ExplainAuthorityRequest {
                profile,
                role: Some(request.role.into()),
                resource: Some(request.resource.into()),
                action: p::PermissionAction::from(request.action) as i32,
            },
            ExplainAuthority
        ),
        GuideRequest::InspectValidation(request) => call!(
            inspect_validation,
            p::InspectValidationRequest {
                profile,
                table: Some(request.table.into()),
                column: request.column.map(Into::into),
            },
            InspectValidation
        ),
        GuideRequest::DiagnosticSummary(request) => call!(
            diagnostic_summary,
            p::DiagnosticSummaryRequest {
                profile,
                component: request
                    .component
                    .map(|id| p::DiagnosticComponent::from(id) as i32),
            },
            DiagnosticSummary
        ),
    })
}

fn last_error(snapshot: &UiSnapshot) -> Result<FluentKey, GuideError> {
    snapshot.last_error_key.clone().ok_or(GuideError::Unknown)
}

fn authorized<T>(session: &GuideSession, message: T) -> Result<tonic::Request<T>, GuideError> {
    let mut request = crate::transport::authenticated_request(Some(&session.token), message)
        .map_err(|_| GuideError::Unavailable)?;
    request.set_timeout(REQUEST_TIMEOUT);
    Ok(request)
}

#[cfg(test)]
mod ui_guide_tests {
    use super::*;
    use ui_guide::catalog::Step;
    use ui_guide::types::{InstructionId, Language, ModeKind, OverlayKind};

    fn snapshot() -> UiSnapshot {
        UiSnapshot {
            client_kind: ClientKind::Tui,
            logged_in: true,
            page: PageKind::Intro,
            current_table: None,
            mode: ModeKind::General,
            focus: ui_guide::types::FocusKind::None,
            overlay: OverlayKind::None,
            active_keys: Vec::new(),
            language: Language::English,
            last_error_key: None,
        }
    }

    fn host() -> (Host, GuidePublisher) {
        let publisher = GuidePublisher::default();
        (
            Host {
                publisher: publisher.clone(),
            },
            publisher,
        )
    }

    #[tokio::test]
    async fn ui_guide_nothing_answers_before_the_first_snapshot() {
        let (host, _) = host();
        let error = host
            .handle(GuideRequest::WhereAmI(Empty {}))
            .await
            .unwrap_err();
        assert_eq!(error, GuideError::Unavailable);
    }

    #[tokio::test]
    async fn ui_guide_local_tools_need_no_session() {
        let (host, publisher) = host();
        publisher.publish(snapshot(), None);
        assert!(matches!(
            host.handle(GuideRequest::WhereAmI(Empty {})).await,
            Ok(GuideResponse::WhereAmI(_))
        ));
    }

    #[tokio::test]
    async fn ui_guide_server_tools_need_a_session() {
        let (host, publisher) = host();
        publisher.publish(snapshot(), None);
        let error = host
            .handle(GuideRequest::ListTables(Empty {}))
            .await
            .unwrap_err();
        assert_eq!(error, GuideError::Unavailable);
    }

    #[tokio::test]
    async fn ui_guide_no_last_error_is_a_plain_unknown() {
        let (host, publisher) = host();
        publisher.publish(snapshot(), None);
        let response = host
            .handle(GuideRequest::ExplainError(ExplainErrorRequest {
                key: ErrorKey::Last,
            }))
            .await
            .unwrap();
        assert!(matches!(
            response,
            GuideResponse::ExplainError(ErrorExplanation {
                known: false,
                template: None
            })
        ));
    }

    #[test]
    fn ui_guide_status_text_never_survives() {
        let error = outcome(tonic::Status::internal("HOSTILE row data"));
        assert!(!format!("{error:?} {error}").contains("HOSTILE"));
        assert_eq!(
            outcome(tonic::Status::permission_denied("HOSTILE")),
            GuideError::Denied
        );
    }

    #[test]
    fn ui_guide_steps_get_the_users_own_keys() {
        let step = |kind| Step {
            kind,
            keys: Vec::new(),
            open: None,
            typed: Vec::new(),
        };
        let mut response = GuideResponse::RouteTo(Route {
            reachable: true,
            steps: vec![
                step(StepKind::Action(ActionId::Save)),
                step(StepKind::Action(ActionId::Print)),
                step(StepKind::instruction(InstructionId::ALL[0])),
            ],
        });
        let known = vec![ActionKeys {
            action: ActionId::Save,
            keys: vec!["ctrl+s".into()],
        }];
        attach_keys(&mut response, &known, &[], &snapshot());
        let GuideResponse::RouteTo(route) = response else {
            unreachable!();
        };
        assert_eq!(route.steps[0].keys, ["ctrl+s"]);
        assert!(route.steps[1].keys.is_empty());
        assert!(route.steps[2].keys.is_empty());
    }

    fn route(kinds: Vec<StepKind>) -> GuideResponse {
        GuideResponse::RouteTo(Route {
            reachable: true,
            steps: kinds
                .into_iter()
                .map(|kind| Step {
                    kind,
                    keys: Vec::new(),
                    open: None,
                    typed: Vec::new(),
                })
                .collect(),
        })
    }

    fn steps(response: GuideResponse) -> Vec<Step> {
        let GuideResponse::RouteTo(route) = response else {
            unreachable!();
        };
        route.steps
    }

    /// Keys for a page do nothing while the user is typing, so getting out comes first,
    /// with the key that works in the mode they are in now.
    #[test]
    fn ui_guide_routes_start_by_leaving_what_blocks_the_keys() {
        let leaving = |mode, overlay| {
            let mut snapshot = snapshot();
            snapshot.mode = mode;
            snapshot.overlay = overlay;
            snapshot.active_keys = vec![ui_guide::snapshot::ActiveKey {
                keys: vec!["Esc".into()],
                action: ActiveAction::Action(ActionId::Exit),
                description: "Exit".into(),
            }];
            let mut response = route(vec![StepKind::Action(ActionId::Save)]);
            attach_keys(&mut response, &[], &[], &snapshot);
            steps(response)
        };
        let typing = leaving(ModeKind::Insert, OverlayKind::None);
        assert!(matches!(typing[0].kind, StepKind::Action(ActionId::Exit)));
        assert_eq!(typing[0].keys, ["Esc"]);
        assert_eq!(typing.len(), 2);

        let picker = leaving(ModeKind::General, OverlayKind::Picker);
        assert!(matches!(picker[0].kind, StepKind::Action(ActionId::Exit)));

        let dialog = leaving(ModeKind::General, OverlayKind::Dialog);
        assert!(matches!(
            dialog[0].kind,
            StepKind::Instruction { id: InstructionId::AnswerDialog, .. }
        ));

        assert_eq!(leaving(ModeKind::Normal, OverlayKind::None).len(), 1);
        assert_eq!(leaving(ModeKind::General, OverlayKind::None).len(), 1);

        // Already there: nothing to do, so nothing to leave.
        let mut snapshot = snapshot();
        snapshot.mode = ModeKind::Insert;
        let mut response = route(Vec::new());
        attach_keys(&mut response, &[], &[], &snapshot);
        assert!(steps(response).is_empty());
    }

    #[test]
    fn ui_guide_command_and_focus_steps_get_what_the_user_presses() {
        let known = vec![
            ActionKeys {
                action: ActionId::EnterCommandMode,
                keys: vec![":".into()],
            },
            ActionKeys {
                action: ActionId::NavDown,
                keys: vec!["Down".into(), "j".into()],
            },
        ];
        let commands = vec![CommandWords {
            alias: ui_guide::types::CommandAlias::Print,
            words: vec!["print".into(), "tlac".into()],
        }];
        let mut response = route(vec![
            StepKind::Command(ui_guide::types::CommandAlias::Print),
            StepKind::instruction(InstructionId::OpenAdmin),
            StepKind::instruction(InstructionId::TuiProfileFirst),
        ]);
        attach_keys(&mut response, &known, &commands, &snapshot());
        let steps = steps(response);
        assert_eq!(steps[0].keys, [":"]);
        assert_eq!(steps[0].typed, ["print", "tlac"]);
        assert_eq!(steps[1].keys, ["Down", "j"]);
        assert!(steps[2].keys.is_empty());
    }

    #[test]
    fn ui_guide_gui_steps_name_what_is_on_screen() {
        let response = |page, language| {
            let mut response = route(vec![StepKind::Nav(ui_guide::types::GuiRoute::Accounting)]);
            let mut snapshot = snapshot();
            snapshot.page = page;
            snapshot.language = language;
            let known = vec![ActionKeys {
                action: ActionId::EnterCommandMode,
                keys: vec![":".into()],
            }];
            attach_keys(&mut response, &known, &[], &snapshot);
            let GuideResponse::RouteTo(route) = response else {
                unreachable!();
            };
            route.steps[0].open.clone().unwrap()
        };
        let home = response(PageKind::Home, Language::Slovak);
        assert_eq!(home.sidebar_label.as_deref(), Some("Účtovníctvo"));
        assert_eq!(home.palette_keys, [":"]);
        // The palette key means something else on a record page.
        assert!(response(PageKind::TableForm, Language::English).palette_keys.is_empty());
    }

    use std::sync::Mutex;
    use tonic::{Request, Response, Status};

    #[derive(Debug, Clone, PartialEq)]
    struct Seen {
        authorization: String,
        profile: String,
        client_kind: i32,
    }

    #[derive(Clone, Default)]
    struct Stub(Arc<Mutex<Vec<Seen>>>);

    macro_rules! stub {
        ($($method:ident($request:ident) -> $reply:path => $status:ident;)*) => {
            #[tonic::async_trait]
            impl p::ui_assistance_server::UiAssistance for Stub {
                async fn list_tables(
                    &self,
                    request: Request<p::ListTablesRequest>,
                ) -> Result<Response<p::Tables>, Status> {
                    self.0.lock().unwrap().push(Seen {
                        authorization: authorization(&request),
                        profile: request.get_ref().profile.clone(),
                        client_kind: 0,
                    });
                    Ok(Response::new(p::Tables::default()))
                }
                async fn route_to(
                    &self,
                    request: Request<p::RouteToRequest>,
                ) -> Result<Response<p::Route>, Status> {
                    self.0.lock().unwrap().push(Seen {
                        authorization: authorization(&request),
                        profile: request.get_ref().profile.clone(),
                        client_kind: request.get_ref().client_kind,
                    });
                    Ok(Response::new(
                        Route {
                            reachable: true,
                            steps: vec![ui_guide::catalog::Step {
                                kind: StepKind::Action(ActionId::Save),
                                keys: Vec::new(),
                                open: None,
                                typed: Vec::new(),
                            }],
                        }
                        .into(),
                    ))
                }
                $(async fn $method(
                    &self,
                    _: Request<p::$request>,
                ) -> Result<Response<$reply>, Status> {
                    Err(Status::$status("HOSTILE row data"))
                })*
            }
        };
    }

    stub! {
        find_destination(FindDestinationRequest) -> p::Destinations => internal;
        how_to(HowToRequest) -> p::WorkflowHelp => internal;
        why_blocked(WhyBlockedRequest) -> p::BlockExplanation => permission_denied;
        explain_field(ExplainFieldRequest) -> p::FieldExplanation => internal;
        explain_error(ExplainErrorRequest) -> p::ErrorExplanation => internal;
        search_help(SearchHelpRequest) -> p::HelpResults => internal;
        my_permissions(MyPermissionsRequest) -> p::Permissions => internal;
        accounting_state(AccountingStateRequest) -> p::AccountingState => internal;
        module_status(ModuleStatusRequest) -> p::Modules => unauthenticated;
        inspect_schema(InspectSchemaRequest) -> p::Schema => internal;
        explain_authority(ExplainAuthorityRequest) -> p::Authority => internal;
        inspect_validation(InspectValidationRequest) -> p::Validation => internal;
        diagnostic_summary(DiagnosticSummaryRequest) -> p::Diagnostics => internal;
    }

    fn authorization<T>(request: &Request<T>) -> String {
        request
            .metadata()
            .get("authorization")
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_string()
    }

    /// A host connected over real gRPC to a stub standing in for the server.
    async fn connected() -> (Host, Stub) {
        let stub = Stub::default();
        let incoming =
            tonic::transport::server::TcpIncoming::bind(([127, 0, 0, 1], 0).into()).unwrap();
        let address = incoming.local_addr().unwrap();
        let service = p::ui_assistance_server::UiAssistanceServer::new(stub.clone());
        tokio::spawn(
            tonic::transport::Server::builder()
                .add_service(service)
                .serve_with_incoming(incoming),
        );
        let channel = tonic::transport::Endpoint::from_shared(format!("http://{address}"))
            .unwrap()
            .connect_lazy();
        let (host, publisher) = host();
        publisher.set_action_keys(vec![ActionKeys {
            action: ActionId::Save,
            keys: vec!["ctrl+s".into()],
        }]);
        publisher.publish(
            snapshot(),
            Some(GuideSession {
                channel,
                token: "access-token".into(),
                profile: Some("session_profile".into()),
            }),
        );
        (host, stub)
    }

    #[tokio::test]
    async fn ui_guide_requests_carry_the_session_not_the_models_choices() {
        let (host, stub) = connected().await;
        host.handle(GuideRequest::ListTables(Empty {})).await.unwrap();
        let response = host
            .handle(GuideRequest::RouteTo(RouteToRequest {
                destination: ui_guide::catalog::DestinationRef {
                    id: ui_guide::types::DestinationId::Intro,
                    table: None,
                },
            }))
            .await
            .unwrap();
        let seen = stub.0.lock().unwrap().clone();
        assert_eq!(seen.len(), 2);
        for call in &seen {
            assert_eq!(call.authorization, "Bearer access-token");
            assert_eq!(call.profile, "session_profile");
        }
        // The model cannot say which client it is: it is always this one.
        assert_eq!(seen[1].client_kind, p::ClientKind::from(ClientKind::Tui) as i32);
        let GuideResponse::RouteTo(route) = &response else {
            panic!("unexpected response");
        };
        assert_eq!(route.steps[0].keys, ["ctrl+s"]);
        let answer = serde_json::to_string(&response).unwrap();
        assert!(!answer.contains("access-token") && !answer.contains("session_profile"));
    }

    #[tokio::test]
    async fn ui_guide_server_errors_reach_the_model_without_their_text() {
        let (host, _) = connected().await;
        let cases = [
            (GuideRequest::MyPermissions(Empty {}), GuideError::Internal),
            (
                GuideRequest::ModuleStatus(ModuleStatusRequest { module: None }),
                GuideError::Unavailable,
            ),
        ];
        for (request, expected) in cases {
            let error = host.handle(request).await.unwrap_err();
            assert_eq!(error, expected);
            assert!(!format!("{error:?} {error}").contains("HOSTILE"));
        }
    }
}
