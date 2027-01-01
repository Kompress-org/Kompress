//! The running client's side of the UI guide, shared by the TUI and the GUI.
//!
//! This is the only place that holds both the session and a guide request. It answers
//! local tools from the published snapshot and forwards the rest to `UiAssistance`.
//! Responses are the typed allowlist from `ui_guide`, and every failure becomes a bare
//! `GuideError`: a server's status text can carry row data, so it stops here.
use common::proto::kompress::ui_assistance::{self as p, ui_assistance_client::UiAssistanceClient};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tonic::transport::Channel;
use ui_guide::protocol::*;
use ui_guide::snapshot::{UiGuideConfig, UiSnapshot, answer_local};
use ui_guide::types::ClientKind;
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
}

/// The client publishes its current state here, and the socket reads it.
#[derive(Clone, Default)]
pub struct GuidePublisher(Arc<RwLock<Published>>);

impl GuidePublisher {
    pub fn publish(&self, snapshot: UiSnapshot, session: Option<GuideSession>) {
        if let Ok(mut published) = self.0.write() {
            published.snapshot = Some(snapshot);
            published.session = session;
        }
    }

    pub fn current_snapshot(&self) -> Option<UiSnapshot> {
        self.0
            .read()
            .ok()
            .and_then(|published| published.snapshot.clone())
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

/// The same host the socket serves, for callers inside this process. Opens no socket.
pub fn in_process_host(publisher: GuidePublisher) -> Arc<dyn GuideHost> {
    Arc::new(Host { publisher })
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
            let session = published.session.ok_or(GuideError::Unavailable)?;
            forward(&session, request).await
        })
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

/// The model only says what it wants. The profile comes from the session, never from the model.
async fn forward(session: &GuideSession, request: GuideRequest) -> Result<GuideResponse, GuideError> {
    let mut client = UiAssistanceClient::new(session.channel.clone());
    let profile_name = session.profile.clone().unwrap_or_default();
    macro_rules! call {
        ($method:ident, $message:expr, $variant:ident) => {{
            let request = authorized(session, $message)?;
            GuideResponse::$variant(read(client.$method(request).await.map_err(outcome)?)?)
        }};
    }
    Ok(match request {
        GuideRequest::WhereAmI(_)
        | GuideRequest::ActiveKeys(_)
        | GuideRequest::ExplainKey(_)
        | GuideRequest::Navigation(_) => {
            return Err(GuideError::Internal);
        }
        GuideRequest::ListTables(_) => {
            call!(list_tables, p::ListTablesRequest { profile_name }, ListTables)
        }
        GuideRequest::ExplainField(request) => call!(
            explain_field,
            p::ExplainFieldRequest {
                profile_name,
                table: Some(request.table.into()),
                column: Some(request.column.into()),
            },
            ExplainField
        ),
        GuideRequest::ExplainError(request) => call!(
            explain_error,
            p::ExplainErrorRequest {
                profile_name,
                key: request.key.as_str().to_string(),
            },
            ExplainError
        ),
        GuideRequest::SearchHelp(request) => call!(
            search_help,
            p::SearchHelpRequest {
                profile_name,
                query: request.query,
            },
            SearchHelp
        ),
        GuideRequest::MyPermissions(_) => call!(
            my_permissions,
            p::MyPermissionsRequest { profile_name },
            MyPermissions
        ),
        GuideRequest::AccountingState(_) => call!(
            accounting_state,
            p::AccountingStateRequest { profile_name },
            AccountingState
        ),
        GuideRequest::ModuleStatus(request) => call!(
            module_status,
            p::ModuleStatusRequest {
                profile_name,
                module: request.module,
            },
            ModuleStatus
        ),
        GuideRequest::InspectSchema(request) => call!(
            inspect_schema,
            p::InspectSchemaRequest {
                profile_name,
                table: Some(request.table.into()),
            },
            InspectSchema
        ),
        GuideRequest::ExplainAuthority(request) => call!(
            explain_authority,
            p::ExplainAuthorityRequest {
                profile_name,
                role: Some(request.role.into()),
                resource: Some(request.resource.into()),
                action: p::PermissionAction::from(request.action) as i32,
            },
            ExplainAuthority
        ),
        GuideRequest::InspectValidation(request) => call!(
            inspect_validation,
            p::InspectValidationRequest {
                profile_name,
                table: Some(request.table.into()),
                column: request.column.map(Into::into),
            },
            InspectValidation
        ),
        GuideRequest::DiagnosticSummary(request) => call!(
            diagnostic_summary,
            p::DiagnosticSummaryRequest {
                profile_name,
                component: request
                    .component
                    .map(|id| p::DiagnosticComponent::from(id) as i32),
            },
            DiagnosticSummary
        ),
    })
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
    use std::sync::Mutex;
    use tonic::{Request, Response, Status};
    use ui_guide::types::{FocusKind, Language, ModeKind, OverlayKind};

    fn snapshot() -> UiSnapshot {
        UiSnapshot {
            client_kind: ClientKind::Tui,
            logged_in: true,
            page: "intro".into(),
            current_table: None,
            mode: ModeKind::General,
            focus: FocusKind::None,
            overlay: OverlayKind::None,
            active_keys: Vec::new(),
            navigation: Vec::new(),
            screen_title: None,
            screen_sections: Vec::new(),
            screen_actions: Vec::new(),
            language: Language::English,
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

    #[test]
    fn ui_guide_status_text_never_survives() {
        let error = outcome(tonic::Status::internal("HOSTILE row data"));
        assert!(!format!("{error:?} {error}").contains("HOSTILE"));
        assert_eq!(
            outcome(tonic::Status::permission_denied("HOSTILE")),
            GuideError::Denied
        );
    }

    #[derive(Debug, Clone, PartialEq)]
    struct Seen {
        authorization: String,
        profile: String,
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
                        profile: request.get_ref().profile_name.clone(),
                    });
                    Ok(Response::new(p::Tables::default()))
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
        let response = host
            .handle(GuideRequest::ListTables(Empty {}))
            .await
            .unwrap();
        let seen = stub.0.lock().unwrap().clone();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].authorization, "Bearer access-token");
        assert_eq!(seen[0].profile, "session_profile");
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
