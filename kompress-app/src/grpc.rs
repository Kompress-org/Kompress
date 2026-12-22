use crate::search::SearchGrpc;
mod reporting;
pub use crate::transport::PostOperation;
use crate::transport::{
    DEFAULT_GRPC_ENDPOINT, authenticated_request as request_with_auth_token, connect_channel,
    retryable_write_status,
};
use anyhow::{Context, Result, anyhow};
use common::proto::kompress::accounting::{
    AccountingPeriod, AccountingStatus, ApproveProfileRequest,
    CloseAccountingPeriodRequest, ConfigureAccountingPeriodRequest,
    GetAccountingStatusRequest, GetJournalRequest, GetProfileApprovalRequest,
    GetTrialBalanceRequest, GetTrialBalanceResponse, Journal, ListAccountingPeriodsRequest,
    ListAccountingPeriodsResponse, ListCarryForwardRequest, ListCarryForwardResponse,
    ListPeriodBalancesRequest, ListPeriodBalancesResponse, ListUnbalancedJournalsRequest,
    ListUnbalancedJournalsResponse, ProfileApproval, ReopenAccountingPeriodRequest,
    SearchJournalsRequest, SearchJournalsResponse, accounting_client::AccountingClient,
};
use common::proto::kompress::analytics::analytics_service_client::AnalyticsServiceClient;
use common::proto::kompress::carry_rules::{
    ResetMyCarryRulesRequest, SetCarryRulesRequest, SetCarryRulesResponse, SetMyCarryRulesRequest,
};
use common::proto::kompress::common::Empty;
use common::proto::kompress::document_data::{
    DocumentRevisionRequest, GetDocumentRequest, GetDocumentResponse, GetDocumentTemplateVersionRequest,
    GetDocumentTemplateVersionResponse, GetDocumentVersionRequest, GetDocumentVersionResponse,
    GetDocumentsRequest, GetDocumentsResponse, ListDocumentTemplatesRequest,
    ListDocumentTemplatesResponse, ListEnabledDocumentTemplatesRequest,
    PrepareDocumentRequest, PrepareDocumentResponse, RefreshDocumentDraftRequest,
    RegisterDocumentTemplateRequest, RegisterDocumentTemplateResponse,
    document_data_service_client::DocumentDataServiceClient,
};
use common::proto::kompress::ecb::ecb_service_client::EcbServiceClient;
use common::proto::kompress::exchange_rates::{
    GetProfileExchangeRateSettingsRequest, ProfileExchangeRateSettings,
    exchange_rate_service_client::ExchangeRateServiceClient,
};
use common::proto::kompress::search::{
    ChildConstraint, ColumnConstraint, LinkedConstraint, MatchMode, SearchOrder, SearchRequest, SearchResponse,
};
use common::proto::kompress::posting_templates::{
    self as posting_templates, posting_templates_client::PostingTemplatesClient,
};
use common::proto::kompress::search2::search2_client::Search2Client;
use common::proto::kompress::table_definition::{
    ApplyInvoiceTemplateTableRequest, CreateCustomExchangeRatesTableRequest,
    CreateCustomExchangeRatesTableResponse, CreateInvoiceTemplateTableResponse,
    GetProfileDetailsRequest, GetProfileDetailsResponse, GetTableCatalogRequest,
    GetTableCatalogResponse, ListColumnTypesResponse, PostTableDefinitionRequest,
    ProfileTreeResponse, PutTableDefinitionRequest, PutTableDefinitionResponse,
    SetColumnFormVisibilityRequest, SetColumnFormVisibilityResponse, SetColumnOptionAliasesRequest,
    SetColumnOptionAliasesResponse, SetColumnPresentationRequest, SetColumnPresentationResponse,
    TableDefinitionResponse, table_definition_client::TableDefinitionClient,
};
use common::proto::kompress::table_script::{
    GetTableScriptsRequest, GetTableScriptsResponse, HydrateScriptDependenciesRequest,
    HydrateScriptDependenciesResponse, PostTableScriptRequest, TableScriptResponse,
    table_script_client::TableScriptClient,
};
use common::proto::kompress::table_interaction::{
    GetTableInteractionsRequest, SetTableInteractionsRequest,
    table_interaction_client::TableInteractionClient,
};
use common::proto::kompress::table_structure::table_structure_service_client::TableStructureServiceClient;
use common::proto::kompress::table_structure::{
    GetTableImportDescriptorRequest, GetTableImportDescriptorResponse, GetTableStructureRequest,
    GetTableStructureResponse, TableStructureResponse,
};
use common::proto::kompress::table_validation::{
    ApplyValidationSetRequest, ApplyValidationSetResponse, DeleteValidationRuleRequest,
    DeleteValidationRuleResponse, DeleteValidationSetRequest, DeleteValidationSetResponse,
    FieldValidation, GetTableValidationRequest, ListValidationRulesRequest,
    ListValidationRulesResponse, ListValidationSetsRequest, ListValidationSetsResponse,
    ReplaceTableValidationRequest, ReplaceTableValidationResponse, TableValidationResponse,
    UpdateFieldValidationRequest, UpdateFieldValidationResponse, UpsertValidationRuleRequest,
    UpsertValidationRuleResponse, UpsertValidationSetRequest, UpsertValidationSetResponse,
    table_validation_service_client::TableValidationServiceClient,
};
use common::proto::kompress::tables_data::{
    AbortTableDataImportRequest, AbortTableDataImportResponse, BeginTableDataImportRequest,
    BeginTableDataImportResponse, SaveRowVersionRequest, SaveRowVersionResponse,
    CommitTableDataImportRequest, CommitTableDataImportResponse, DeleteTableDataRequest,
    DeleteTableDataResponse, GetAdjacentTableDataRequest, GetAdjacentTableDataResponse,
    GetLastTableDataRequest, GetLastTableDataResponse, GetTableDataByPositionRequest,
    GetTableDataCountRequest, GetTableDataRequest, GetTableDataResponse, PostTableDataRequest,
    RecordChangePreview, PostTableDataResponse, PutTableDataConfirmedRequest,
    PutTableDataRequest, PutTableDataResponse, RowIdDirection,
    RowNavigationMode, StageTableDataImportRequest, StageTableDataImportResponse,
    TableUpdateImpactRequest, TableUpdateImpactResponse, tables_data_client::TablesDataClient,
};
use common::proto::kompress::common::CellWrite;
use std::collections::HashMap;
use tonic::Request;
use tonic::transport::Channel;

#[derive(Clone)]
pub struct GrpcClient {
    pub channel: Channel,
    table_structure_client: TableStructureServiceClient<Channel>,
    table_definition_client: TableDefinitionClient<Channel>,
    table_script_client: TableScriptClient<Channel>,
    table_interaction_client: TableInteractionClient<Channel>,
    tables_data_client: TablesDataClient<Channel>,
    document_data_client: DocumentDataServiceClient<Channel>,
    search_client: SearchGrpc,
    table_validation_client: TableValidationServiceClient<Channel>,
    posting_templates_client: PostingTemplatesClient<Channel>,
    accounting_client: AccountingClient<Channel>,
    exchange_rate_client: ExchangeRateServiceClient<Channel>,
    ecb_client: EcbServiceClient<Channel>,
    analytics_client: AnalyticsServiceClient<Channel>,
    search2_client: Search2Client<Channel>,
    pub auth_token: Option<String>,
}

impl GrpcClient {
    pub async fn list_company_sources(
        &mut self,
        input: common::proto::kompress::companies::ListCompanySourcesRequest,
    ) -> Result<Vec<common::proto::kompress::companies::CompanyDirectory>> {
        let mut request = self.authenticated_request(input)?;
        request.set_timeout(std::time::Duration::from_secs(8));
        let response =
            common::proto::kompress::companies::companies_client::CompaniesClient::new(
                self.channel.clone(),
            )
            .list_company_sources(request)
            .await?
            .into_inner();
        response.directories.into_iter().map(|directory| {
            common::proto::kompress::companies::CompanyDirectory::parse(directory)
                .map_err(anyhow::Error::msg)
        }).collect()
    }

    pub async fn search_companies(
        &mut self,
        input: common::proto::kompress::companies::SearchCompaniesRequest,
    ) -> Result<common::proto::kompress::companies::SearchCompaniesResponse> {
        let mut request = self.authenticated_request(input)?;
        request.set_timeout(std::time::Duration::from_secs(8));
        Ok(
            common::proto::kompress::companies::companies_client::CompaniesClient::new(
                self.channel.clone(),
            )
            .search_companies(request)
            .await?
            .into_inner(),
        )
    }

    pub async fn select_company(
        &mut self,
        input: common::proto::kompress::companies::SelectCompanyRequest,
    ) -> Result<common::proto::kompress::companies::SelectCompanyResponse> {
        let mut request = self.authenticated_request(input)?;
        request.set_timeout(std::time::Duration::from_secs(8));
        Ok(
            common::proto::kompress::companies::companies_client::CompaniesClient::new(
                self.channel.clone(),
            )
            .select_company(request)
            .await?
            .into_inner(),
        )
    }

    pub async fn new() -> Result<Self> {
        let endpoint =
            std::env::var("GRPC_ENDPOINT").unwrap_or_else(|_| DEFAULT_GRPC_ENDPOINT.to_string());
        Self::connect(&endpoint).await
    }

    pub async fn connect(endpoint: &str) -> Result<Self> {
        Self::from_channel(connect_channel(endpoint).await?)
    }

    pub fn from_channel(channel: Channel) -> Result<Self> {
        let table_structure_client = TableStructureServiceClient::new(channel.clone());
        let table_definition_client = TableDefinitionClient::new(channel.clone());
        let table_script_client = TableScriptClient::new(channel.clone());
        let table_interaction_client = TableInteractionClient::new(channel.clone());
        let tables_data_client = TablesDataClient::new(channel.clone());
        let document_data_client = DocumentDataServiceClient::new(channel.clone())
            .max_decoding_message_size(64 * 1024 * 1024)
            .max_encoding_message_size(64 * 1024 * 1024);
        let search_client = SearchGrpc::new(channel.clone());
        let table_validation_client = TableValidationServiceClient::new(channel.clone());
        let posting_templates_client = PostingTemplatesClient::new(channel.clone());
        let accounting_client = AccountingClient::new(channel.clone());
        let exchange_rate_client = ExchangeRateServiceClient::new(channel.clone());
        let ecb_client = EcbServiceClient::new(channel.clone());
        let analytics_client = AnalyticsServiceClient::new(channel.clone());
        let search2_client = Search2Client::new(channel.clone());

        Ok(Self {
            channel,
            table_structure_client,
            table_definition_client,
            table_script_client,
            table_interaction_client,
            tables_data_client,
            document_data_client,
            search_client,
            table_validation_client,
            posting_templates_client,
            accounting_client,
            exchange_rate_client,
            ecb_client,
            analytics_client,
            search2_client,
            auth_token: None,
        })
    }

    // Expose the shared channel so other typed clients can reuse it.
    pub fn channel(&self) -> Channel {
        self.channel.clone()
    }

    pub fn set_auth_token(&mut self, auth_token: Option<String>) {
        self.auth_token = auth_token;
    }

    pub async fn hydrate_script_dependencies(
        &mut self,
        profile_name: String,
        table_name: String,
        row_id: i64,
        row_data: HashMap<String, common::proto::kompress::common::CellValue>,
    ) -> Result<HydrateScriptDependenciesResponse> {
        let request = self.authenticated_request(HydrateScriptDependenciesRequest {
            profile_name,
            table_name,
            row_id,
            row_data,
        })?;
        let response = self
            .table_script_client
            .hydrate_script_dependencies(request)
            .await
            .context("gRPC HydrateScriptDependencies call failed")?;
        Ok(response.into_inner())
    }

    fn authenticated_request<T>(&self, message: T) -> Result<Request<T>> {
        request_with_auth_token(self.auth_token.as_deref(), message)
    }

    pub async fn get_journal(&mut self, profile_name: String, journal_id: i64) -> Result<Journal> {
        let request = self.authenticated_request(GetJournalRequest {
            profile_name,
            journal_id,
            include_deleted: false,
        })?;
        let response = self
            .accounting_client
            .get_journal(request)
            .await
            .context("gRPC GetJournal call failed")?;
        Ok(response.into_inner())
    }


    pub async fn search_journals(
        &mut self,
        profile_name: String,
        name_query: String,
        page_size: i32,
        page_token: String,
    ) -> Result<SearchJournalsResponse> {
        let request = self.authenticated_request(SearchJournalsRequest {
            profile_name,
            name_query,
            page_size,
            page_token,
            ..Default::default()
        })?;
        let response = self
            .accounting_client
            .search_journals(request)
            .await
            .context("gRPC SearchJournals call failed")?;
        Ok(response.into_inner())
    }

    pub async fn search_journals_filtered(
        &mut self,
        request: SearchJournalsRequest,
    ) -> Result<SearchJournalsResponse> {
        let request = self.authenticated_request(request)?;
        let response = self
            .accounting_client
            .search_journals(request)
            .await
            .context("gRPC SearchJournals call failed")?;
        Ok(response.into_inner())
    }

    pub async fn get_accounting_period(&mut self, period_id: i64) -> Result<AccountingPeriod> {
        let request = self.authenticated_request(
            common::proto::kompress::accounting::GetAccountingPeriodRequest { period_id },
        )?;
        Ok(self
            .accounting_client
            .get_accounting_period(request)
            .await
            .context("gRPC GetAccountingPeriod call failed")?
            .into_inner())
    }

    pub async fn close_journal(
        &mut self,
        profile_name: String,
        journal_id: i64,
    ) -> Result<Journal> {
        let request =
            self.authenticated_request(common::proto::kompress::accounting::CloseJournalRequest {
                profile_name,
                journal_id,
            })?;
        Ok(self
            .accounting_client
            .close_journal(request)
            .await
            .context("gRPC CloseJournal call failed")?
            .into_inner())
    }

    pub async fn reopen_journal(
        &mut self,
        profile_name: String,
        journal_id: i64,
    ) -> Result<Journal> {
        let request =
            self.authenticated_request(common::proto::kompress::accounting::ReopenJournalRequest {
                profile_name,
                journal_id,
            })?;
        Ok(self
            .accounting_client
            .reopen_journal(request)
            .await
            .context("gRPC ReopenJournal call failed")?
            .into_inner())
    }

    pub async fn get_accounting_status(
        &mut self,
        profile_name: String,
    ) -> Result<AccountingStatus> {
        let request = self.authenticated_request(GetAccountingStatusRequest { profile_name })?;
        Ok(self
            .accounting_client
            .get_accounting_status(request)
            .await
            .context("gRPC GetAccountingStatus call failed")?
            .into_inner())
    }

    pub async fn list_unbalanced_journals(
        &mut self,
        request: ListUnbalancedJournalsRequest,
    ) -> Result<ListUnbalancedJournalsResponse> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .accounting_client
            .list_unbalanced_journals(request)
            .await
            .context("gRPC ListUnbalancedJournals call failed")?
            .into_inner())
    }

    pub async fn configure_accounting_period(
        &mut self,
        request: ConfigureAccountingPeriodRequest,
    ) -> Result<AccountingPeriod> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .accounting_client
            .configure_accounting_period(request)
            .await
            .context("gRPC ConfigureAccountingPeriod call failed")?
            .into_inner())
    }

    pub async fn close_accounting_period(
        &mut self,
        period_id: i64,
        revaluation_preview: String,
    ) -> Result<AccountingPeriod> {
        let request = self.authenticated_request(CloseAccountingPeriodRequest {
            period_id,
            revaluation_preview,
        })?;
        Ok(self
            .accounting_client
            .close_accounting_period(request)
            .await
            .context("gRPC CloseAccountingPeriod call failed")?
            .into_inner())
    }

    pub async fn reopen_accounting_period(&mut self, period_id: i64) -> Result<AccountingPeriod> {
        let request = self.authenticated_request(ReopenAccountingPeriodRequest { period_id })?;
        Ok(self
            .accounting_client
            .reopen_accounting_period(request)
            .await
            .context("gRPC ReopenAccountingPeriod call failed")?
            .into_inner())
    }

    pub async fn approve_profile(&mut self, profile_name: String) -> Result<ProfileApproval> {
        let request = self.authenticated_request(ApproveProfileRequest { profile_name })?;
        Ok(self
            .accounting_client
            .approve_profile(request)
            .await
            .context("gRPC ApproveProfile call failed")?
            .into_inner())
    }

    pub async fn get_profile_approval(&mut self, profile_name: String) -> Result<ProfileApproval> {
        let request = self.authenticated_request(GetProfileApprovalRequest { profile_name })?;
        Ok(self
            .accounting_client
            .get_profile_approval(request)
            .await
            .context("gRPC GetProfileApproval call failed")?
            .into_inner())
    }

    pub async fn list_accounting_periods(
        &mut self,
        profile_name: String,
    ) -> Result<ListAccountingPeriodsResponse> {
        let request = self.authenticated_request(ListAccountingPeriodsRequest { profile_name })?;
        Ok(self
            .accounting_client
            .list_accounting_periods(request)
            .await
            .context("gRPC ListAccountingPeriods call failed")?
            .into_inner())
    }

    pub async fn list_period_balances(
        &mut self,
        period_id: i64,
        preview_revaluation: bool,
    ) -> Result<ListPeriodBalancesResponse> {
        let request = self.authenticated_request(ListPeriodBalancesRequest {
            period_id,
            preview_revaluation,
        })?;
        Ok(self
            .accounting_client
            .list_period_balances(request)
            .await
            .context("gRPC ListPeriodBalances call failed")?
            .into_inner())
    }

    pub async fn get_trial_balance(&mut self, period_id: i64) -> Result<GetTrialBalanceResponse> {
        let request = self.authenticated_request(GetTrialBalanceRequest { period_id })?;
        Ok(self
            .accounting_client
            .get_trial_balance(request)
            .await
            .context("gRPC GetTrialBalance call failed")?
            .into_inner())
    }

    pub async fn list_carry_forward(
        &mut self,
        target_period_id: i64,
    ) -> Result<ListCarryForwardResponse> {
        let request = self.authenticated_request(ListCarryForwardRequest { target_period_id })?;
        Ok(self
            .accounting_client
            .list_carry_forward(request)
            .await
            .context("gRPC ListCarryForward call failed")?
            .into_inner())
    }

    // Fetch validation rules for a table. Absence of a field in response = no validation.
    pub async fn get_table_validation(
        &mut self,
        profile_name: String,
        table_name: String,
    ) -> Result<TableValidationResponse> {
        let req = GetTableValidationRequest {
            profile_name,
            table_name,
        };
        let request = self.authenticated_request(req)?;
        let resp = self
            .table_validation_client
            .get_table_validation(request)
            .await
            .context("gRPC GetTableValidation call failed")?;
        Ok(resp.into_inner())
    }

    pub async fn update_field_validation(
        &mut self,
        profile_name: String,
        table_name: String,
        data_key: String,
        validation: FieldValidation,
    ) -> Result<UpdateFieldValidationResponse> {
        let req = UpdateFieldValidationRequest {
            profile_name,
            table_name,
            data_key,
            validation: Some(validation),
            update_mask: Some(prost_types::FieldMask {
                paths: [
                    "limits",
                    "pattern",
                    "allowed_values",
                    "external_validation_enabled",
                    "mask",
                    "required",
                    "locked",
                ]
                .into_iter()
                .map(String::from)
                .collect(),
            }),
        };
        let request = self.authenticated_request(req)?;
        let resp = self
            .table_validation_client
            .update_field_validation(request)
            .await
            .context("gRPC UpdateFieldValidation call failed")?;
        Ok(resp.into_inner())
    }

    pub async fn upsert_validation_rule(
        &mut self,
        request: UpsertValidationRuleRequest,
    ) -> Result<UpsertValidationRuleResponse> {
        let request = self.authenticated_request(request)?;
        let resp = self
            .table_validation_client
            .upsert_validation_rule(request)
            .await
            .map_err(|e| anyhow!("gRPC UpsertValidationRule call failed: {}", e))?;
        Ok(resp.into_inner())
    }

    pub async fn upsert_validation_set(
        &mut self,
        request: UpsertValidationSetRequest,
    ) -> Result<UpsertValidationSetResponse> {
        let request = self.authenticated_request(request)?;
        let resp = self
            .table_validation_client
            .upsert_validation_set(request)
            .await
            .map_err(|e| anyhow!("gRPC UpsertValidationSet call failed: {}", e))?;
        Ok(resp.into_inner())
    }

    pub async fn delete_validation_rule(
        &mut self,
        request: DeleteValidationRuleRequest,
    ) -> Result<DeleteValidationRuleResponse> {
        let request = self.authenticated_request(request)?;
        let resp = self
            .table_validation_client
            .delete_validation_rule(request)
            .await
            .context("gRPC DeleteValidationRule call failed")?;
        Ok(resp.into_inner())
    }

    pub async fn delete_validation_set(
        &mut self,
        request: DeleteValidationSetRequest,
    ) -> Result<DeleteValidationSetResponse> {
        let request = self.authenticated_request(request)?;
        let resp = self
            .table_validation_client
            .delete_validation_set(request)
            .await
            .context("gRPC DeleteValidationSet call failed")?;
        Ok(resp.into_inner())
    }

    pub async fn list_validation_rules(
        &mut self,
        profile_name: String,
    ) -> Result<ListValidationRulesResponse> {
        let req = ListValidationRulesRequest { profile_name };
        let request = self.authenticated_request(req)?;
        let resp = self
            .table_validation_client
            .list_validation_rules(request)
            .await
            .context("gRPC ListValidationRules call failed")?;
        Ok(resp.into_inner())
    }

    pub async fn list_validation_sets(
        &mut self,
        profile_name: String,
    ) -> Result<ListValidationSetsResponse> {
        let req = ListValidationSetsRequest { profile_name };
        let request = self.authenticated_request(req)?;
        let resp = self
            .table_validation_client
            .list_validation_sets(request)
            .await
            .context("gRPC ListValidationSets call failed")?;
        Ok(resp.into_inner())
    }

    pub async fn apply_validation_set(
        &mut self,
        request: ApplyValidationSetRequest,
    ) -> Result<ApplyValidationSetResponse> {
        let request = self.authenticated_request(request)?;
        let resp = self
            .table_validation_client
            .apply_validation_set(request)
            .await
            .context("gRPC ApplyValidationSet call failed")?;
        Ok(resp.into_inner())
    }

    pub async fn replace_table_validation(
        &mut self,
        request: ReplaceTableValidationRequest,
    ) -> Result<ReplaceTableValidationResponse> {
        let request = self.authenticated_request(request)?;
        let resp = self
            .table_validation_client
            .replace_table_validation(request)
            .await
            .context("gRPC ReplaceTableValidation call failed")?;
        Ok(resp.into_inner())
    }

    pub async fn get_table_structures(
        &mut self,
        profile_name: String,
        table_names: Vec<String>,
    ) -> Result<GetTableStructureResponse> {
        let grpc_request = GetTableStructureRequest {
            profile_name,
            table_names,
        };
        let request = self.authenticated_request(grpc_request)?;
        let response = self
            .table_structure_client
            .get_table_structure(request)
            .await
            .context("gRPC GetTableStructure call failed")?;
        Ok(response.into_inner())
    }

    pub async fn get_table_structure(
        &mut self,
        profile_name: String,
        table_name: String,
    ) -> Result<TableStructureResponse> {
        let response = self
            .get_table_structures(profile_name.clone(), vec![table_name.clone()])
            .await?;

        response
            .table_structures
            .into_iter()
            .find_map(|(response_table_name, structure)| {
                (response_table_name == table_name).then_some(structure)
            })
            .ok_or_else(|| {
                anyhow!(
                    "GetTableStructure response for profile '{}' did not contain table '{}'",
                    profile_name,
                    table_name
                )
            })
    }

    pub async fn get_table_import_descriptor(
        &mut self,
        profile_name: String,
        table_name: String,
    ) -> Result<GetTableImportDescriptorResponse> {
        let request = self.authenticated_request(GetTableImportDescriptorRequest {
            profile_name,
            table_name,
        })?;
        let response = self
            .table_structure_client
            .get_table_import_descriptor(request)
            .await
            .context("gRPC GetTableImportDescriptor call failed")?;
        Ok(response.into_inner())
    }

    pub async fn get_profile_tree(&mut self) -> Result<ProfileTreeResponse> {
        let request = self.authenticated_request(Empty::default())?;
        let response = self
            .table_definition_client
            .get_profile_tree(request)
            .await
            .context("gRPC GetProfileTree call failed")?;
        Ok(response.into_inner())
    }

    pub async fn get_table_catalog(
        &mut self,
        profile_name: Option<String>,
    ) -> Result<GetTableCatalogResponse> {
        let request = self.authenticated_request(GetTableCatalogRequest { profile_name })?;
        let response = self
            .table_definition_client
            .get_table_catalog(request)
            .await
            .context("gRPC GetTableCatalog call failed")?;
        Ok(response.into_inner())
    }

    pub async fn list_column_types(&mut self) -> Result<ListColumnTypesResponse> {
        let request = self.authenticated_request(Empty::default())?;
        let response = self
            .table_definition_client
            .list_column_types(request)
            .await
            .context("gRPC ListColumnTypes call failed")?;
        Ok(response.into_inner())
    }

    pub async fn get_profile_details(
        &mut self,
        profile_name: String,
    ) -> Result<GetProfileDetailsResponse> {
        let request = self.authenticated_request(GetProfileDetailsRequest { profile_name })?;
        let response = self
            .table_definition_client
            .get_profile_details(request)
            .await
            .context("gRPC GetProfileDetails call failed")?;
        Ok(response.into_inner())
    }

    pub async fn get_profile_accounting_currency(&mut self, profile_name: String) -> Result<String> {
        use common::proto::kompress::table_definition::{
            GetModuleConfigurationRequest, ModuleScope, module_scope,
        };
        let request = self.authenticated_request(GetModuleConfigurationRequest {
            scope: Some(ModuleScope {
                target: Some(module_scope::Target::ProfileName(profile_name)),
            }),
        })?;
        let response = self
            .table_definition_client
            .get_module_configuration(request)
            .await
            .context("gRPC GetModuleConfiguration call failed")?;
        Ok(response.into_inner().accounting_currency)
    }

    pub async fn get_profile_exchange_rate_settings(
        &mut self,
        profile_name: String,
    ) -> Result<ProfileExchangeRateSettings> {
        let request =
            self.authenticated_request(GetProfileExchangeRateSettingsRequest { profile_name })?;
        Ok(self
            .exchange_rate_client
            .get_profile_exchange_rate_settings(request)
            .await
            .context("gRPC GetProfileExchangeRateSettings call failed")?
            .into_inner())
    }

    pub async fn post_table_definition(
        &mut self,
        request: PostTableDefinitionRequest,
    ) -> Result<TableDefinitionResponse> {
        let tonic_request = self.authenticated_request(request)?;
        let response = self
            .table_definition_client
            .post_table_definition(tonic_request)
            .await
            .context("gRPC PostTableDefinition call failed")?;
        Ok(response.into_inner())
    }

    pub async fn create_owned_table(
        &mut self,
        request: common::proto::kompress::table_definition::CreateOwnedTableRequest,
    ) -> Result<TableDefinitionResponse> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .table_definition_client
            .create_owned_table(request)
            .await
            .context("gRPC CreateOwnedTable call failed")?
            .into_inner())
    }

    pub async fn put_table_definition(
        &mut self,
        request: PutTableDefinitionRequest,
    ) -> Result<PutTableDefinitionResponse> {
        let tonic_request = self.authenticated_request(request)?;
        let response = self
            .table_definition_client
            .put_table_definition(tonic_request)
            .await
            .context("gRPC PutTableDefinition call failed")?;
        Ok(response.into_inner())
    }

    pub async fn create_custom_exchange_rates_table(
        &mut self,
        profile_name: String,
    ) -> Result<CreateCustomExchangeRatesTableResponse> {
        let request =
            self.authenticated_request(CreateCustomExchangeRatesTableRequest { profile_name })?;
        let response = self
            .table_definition_client
            .create_custom_exchange_rates_table(request)
            .await
            .context("gRPC CreateCustomExchangeRatesTable call failed")?;
        Ok(response.into_inner())
    }

    pub async fn set_column_presentation(
        &mut self,
        request: SetColumnPresentationRequest,
    ) -> Result<SetColumnPresentationResponse> {
        let tonic_request = self.authenticated_request(request)?;
        let response = self
            .table_definition_client
            .set_column_presentation(tonic_request)
            .await
            .context("gRPC SetColumnPresentation call failed")?;
        Ok(response.into_inner())
    }

    pub async fn set_column_option_aliases(
        &mut self,
        request: SetColumnOptionAliasesRequest,
    ) -> Result<SetColumnOptionAliasesResponse> {
        let tonic_request = self.authenticated_request(request)?;
        let response = self
            .table_definition_client
            .set_column_option_aliases(tonic_request)
            .await
            .context("gRPC SetColumnOptionAliases call failed")?;
        Ok(response.into_inner())
    }

    pub async fn set_column_form_visibility(
        &mut self,
        request: SetColumnFormVisibilityRequest,
    ) -> Result<SetColumnFormVisibilityResponse> {
        let tonic_request = self.authenticated_request(request)?;
        let response = self
            .table_definition_client
            .set_column_form_visibility(tonic_request)
            .await
            .context("gRPC SetColumnFormVisibility call failed")?;
        Ok(response.into_inner())
    }

    pub async fn set_carry_rules(
        &mut self,
        request: SetCarryRulesRequest,
    ) -> Result<SetCarryRulesResponse> {
        let tonic_request = self.authenticated_request(request)?;
        let response = self
            .table_definition_client
            .set_carry_rules(tonic_request)
            .await
            .context("gRPC SetCarryRules call failed")?;
        Ok(response.into_inner())
    }

    pub async fn set_my_carry_rules(&mut self, request: SetMyCarryRulesRequest) -> Result<()> {
        let tonic_request = self.authenticated_request(request)?;
        self.table_definition_client
            .set_my_carry_rules(tonic_request)
            .await
            .context("gRPC SetMyCarryRules call failed")?;
        Ok(())
    }

    pub async fn reset_my_carry_rules(&mut self, request: ResetMyCarryRulesRequest) -> Result<()> {
        let tonic_request = self.authenticated_request(request)?;
        self.table_definition_client
            .reset_my_carry_rules(tonic_request)
            .await
            .context("gRPC ResetMyCarryRules call failed")?;
        Ok(())
    }

    pub async fn post_table_script(
        &mut self,
        request: PostTableScriptRequest,
    ) -> Result<TableScriptResponse> {
        let tonic_request = self.authenticated_request(request)?;
        let response = self
            .table_script_client
            .post_table_script(tonic_request)
            .await
            .context("gRPC PostTableScript call failed")?;
        Ok(response.into_inner())
    }

    pub async fn get_table_scripts(
        &mut self,
        profile_name: String,
        table_name: String,
    ) -> Result<GetTableScriptsResponse> {
        let request = self.authenticated_request(GetTableScriptsRequest {
            profile_name,
            table_name,
        })?;
        let response = self
            .table_script_client
            .get_table_scripts(request)
            .await
            .context("gRPC GetTableScripts call failed")?;
        Ok(response.into_inner())
    }

    /// The table's interaction rules and the row version to send back when
    /// they are replaced.
    pub async fn get_table_interactions(
        &mut self,
        profile_name: String,
        table_name: String,
    ) -> Result<(Vec<common::interaction::TableInteractionRule>, i64)> {
        let request = self.authenticated_request(GetTableInteractionsRequest {
            profile_name,
            table_name,
        })?;
        let response = self
            .table_interaction_client
            .get_table_interactions(request)
            .await
            .context("gRPC GetTableInteractions call failed")?
            .into_inner();
        let rules = common::interaction::rules_from_proto(response.rules).map_err(|error| anyhow!(error))?;
        Ok((rules, response.row_version))
    }

    /// Replaces every interaction rule of the table; returns the new row
    /// version.
    pub async fn set_table_interactions(
        &mut self,
        profile_name: String,
        table_name: String,
        rules: &[common::interaction::TableInteractionRule],
        expected_row_version: i64,
    ) -> Result<i64> {
        let request = self.authenticated_request(SetTableInteractionsRequest {
            profile_name,
            table_name,
            rules: common::interaction::rules_to_proto(rules),
            expected_row_version,
        })?;
        let response = self
            .table_interaction_client
            .set_table_interactions(request)
            .await
            .context("gRPC SetTableInteractions call failed")?;
        Ok(response.into_inner().row_version)
    }

    pub async fn resolve_import_currency(
        &mut self,
        profile_name: &str,
        table_name: &str,
        currency_column: &str,
        link: common::proto::kompress::tables_data::resolve_row_currency_request::Link,
    ) -> Result<String> {
        let request = self.authenticated_request(common::proto::kompress::tables_data::ResolveRowCurrencyRequest {
            profile_name: profile_name.to_string(),
            table_name: table_name.to_string(),
            currency_column: currency_column.to_string(),
            link: Some(link),
        })?;
        Ok(self.tables_data_client.resolve_row_currency(request).await?.into_inner().currency)
    }

    // Existing TablesData methods
    /// What a row's currency becomes once its link field holds `link`. Going
    /// back to the stored link restores the stored currency, since a saved row
    /// does not follow later changes to its source.
    #[allow(clippy::too_many_arguments)]
    pub async fn follow_currency_source(
        &mut self,
        profile_name: String,
        table_name: String,
        currency_column: String,
        link: &str,
        is_account_number: bool,
        stored_link: &str,
        stored_currency: &str,
        paired: &str,
        fill: common::proto::kompress::common::CurrencyFill,
        current_currency: &str,
        amounts_held: bool,
    ) -> Result<common::money_layout::FollowedCurrency> {
        use common::proto::kompress::tables_data::resolve_row_currency_request::Link;
        let source = if is_account_number {
            Some(Link::AccountNumber(link.to_string()))
        } else {
            link.parse().ok().map(Link::LinkId)
        };
        let resolved = if link.trim().is_empty() {
            None
        } else if fill == common::proto::kompress::common::CurrencyFill::LockedToSource
            && link == stored_link && !stored_currency.is_empty() {
            Some(stored_currency.to_string())
        } else if let Some(source) = source {
            let request = self.authenticated_request(
                common::proto::kompress::tables_data::ResolveRowCurrencyRequest {
                    profile_name,
                    table_name,
                    currency_column,
                    link: Some(source),
                },
            )?;
            match self.tables_data_client.resolve_row_currency(request).await {
                Ok(response) => Some(response.into_inner().currency),
                // Only what the link names is unknown; a failed call is an error.
                Err(status)
                    if matches!(
                        status.code(),
                        tonic::Code::NotFound
                            | tonic::Code::InvalidArgument
                            | tonic::Code::FailedPrecondition
                    | tonic::Code::PermissionDenied
                    ) =>
                {
                    None
                }
                Err(status) => {
                    return Err(status).context("gRPC ResolveRowCurrency call failed");
                }
            }
        } else {
            None
        };
        Ok(common::money_layout::follow_source(fill, current_currency, amounts_held, paired, link, resolved.as_deref()))
    }

    pub async fn get_table_data_count(
        &mut self,
        profile_name: String,
        table_name: String,
    ) -> Result<u64> {
        let grpc_request = GetTableDataCountRequest {
            profile_name,
            table_name,
        };
        let request = self.authenticated_request(grpc_request)?;
        let response = self
            .tables_data_client
            .get_table_data_count(request)
            .await
            .context("gRPC GetTableDataCount call failed")?;
        let count = response.into_inner().count;
        u64::try_from(count)
            .with_context(|| format!("gRPC GetTableDataCount returned negative count {count}"))
    }

    pub async fn get_last_table_data(
        &mut self,
        profile_name: String,
        table_name: String,
        navigation_mode: RowNavigationMode,
    ) -> Result<GetLastTableDataResponse> {
        let request = self.authenticated_request(GetLastTableDataRequest {
            profile_name,
            table_name,
            navigation_mode: navigation_mode as i32,
        })?;
        let response = self
            .tables_data_client
            .get_last_table_data(request)
            .await
            .context("gRPC GetLastTableData call failed")?;
        Ok(response.into_inner())
    }

    pub async fn get_adjacent_table_data(
        &mut self,
        profile_name: String,
        table_name: String,
        anchor_id: i64,
        direction: RowIdDirection,
        navigation_mode: RowNavigationMode,
        anchor_position: u64,
    ) -> Result<GetAdjacentTableDataResponse> {
        let request = self.authenticated_request(GetAdjacentTableDataRequest {
            profile_name,
            table_name,
            anchor_id,
            direction: direction as i32,
            navigation_mode: navigation_mode as i32,
            anchor_position,
        })?;
        let response = self
            .tables_data_client
            .get_adjacent_table_data(request)
            .await
            .context("gRPC GetAdjacentTableData call failed")?;
        Ok(response.into_inner())
    }

    pub async fn get_table_data_by_position(
        &mut self,
        profile_name: String,
        table_name: String,
        position: i32,
    ) -> Result<GetTableDataResponse> {
        let grpc_request = GetTableDataByPositionRequest {
            profile_name,
            table_name,
            position,
            record_id: 0,
            navigation_mode: RowNavigationMode::Position as i32,
        };
        let request = self.authenticated_request(grpc_request)?;
        let response = self
            .tables_data_client
            .get_table_data_by_position(request)
            .await
            .context("gRPC GetTableDataByPosition call failed")?;
        Ok(response.into_inner())
    }

    pub async fn get_table_data_with_navigation(
        &mut self,
        profile_name: String,
        table_name: String,
        record_id: i64,
        navigation_mode: RowNavigationMode,
    ) -> Result<GetTableDataResponse> {
        let request = self.authenticated_request(GetTableDataByPositionRequest {
            profile_name,
            table_name,
            position: 0,
            record_id,
            navigation_mode: navigation_mode as i32,
        })?;
        let response = self
            .tables_data_client
            .get_table_data_by_position(request)
            .await
            .context("gRPC navigated GetTableData call failed")?;
        Ok(response.into_inner())
    }

    pub async fn get_table_data(
        &mut self,
        profile_name: String,
        table_name: String,
        id: i64,
    ) -> Result<GetTableDataResponse> {
        let grpc_request = GetTableDataRequest {
            profile_name,
            table_name,
            id,
        };
        let request = self.authenticated_request(grpc_request)?;
        let response = self
            .tables_data_client
            .get_table_data(request)
            .await
            .context("gRPC GetTableData call failed")?;
        Ok(response.into_inner())
    }

    pub async fn get_table_data_version(
        &self,
        profile_name: String,
        table_name: String,
        id: i64,
        version: i64,
    ) -> Result<GetTableDataResponse> {
        let request = self.authenticated_request(
            common::proto::kompress::tables_data::GetTableDataVersionRequest {
                profile_name,
                table_name,
                id,
                version,
            },
        )?;
        Ok(self
            .tables_data_client
            .clone()
            .get_table_data_version(request)
            .await
            .context("gRPC GetTableDataVersion call failed")?
            .into_inner())
    }

    pub async fn delete_table_data(
        &mut self,
        profile_name: String,
        table_name: String,
        record_id: i64,
        expected_revision: i64,
    ) -> Result<DeleteTableDataResponse> {
        let grpc_request = DeleteTableDataRequest {
            profile_name,
            table_name,
            record_id,
            expected_revision,
        };
        let request = self.authenticated_request(grpc_request)?;
        let response = self
            .tables_data_client
            .delete_table_data(request)
            .await
            .context("gRPC DeleteTableData call failed")?;
        Ok(response.into_inner())
    }

    pub async fn describe_posting_template(
        &mut self,
        request: posting_templates::DescribePostingTemplateRequest,
    ) -> Result<posting_templates::PostingTemplateDescription> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .posting_templates_client
            .describe_posting_template(request)
            .await?
            .into_inner())
    }

    pub async fn preview_posting_template(
        &mut self,
        request: posting_templates::ApplyPostingTemplateRequest,
    ) -> Result<posting_templates::PostingTemplatePreview> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .posting_templates_client
            .preview_posting_template(request)
            .await?
            .into_inner())
    }

    pub async fn apply_posting_template(
        &mut self,
        request: posting_templates::ApplyPostingTemplateRequest,
        operation: &PostOperation,
    ) -> Result<posting_templates::ApplyPostingTemplateResponse> {
        let mut request = self.authenticated_request(request)?;
        operation.add_metadata(&mut request)?;
        Ok(self
            .posting_templates_client
            .apply_posting_template(request)
            .await?
            .into_inner())
    }

    pub async fn has_money_conversion(&mut self, profile: String, table: String) -> Result<bool> {
        let schema = self.get_table_structure(profile, table).await?;
        if schema.columns.iter().any(|column| matches!(
            common::field_type::FieldType::parse(&column.field_type),
            Ok(common::field_type::FieldType::Accounting(common::field_type::AccountingField::Accounting))
        ) || (column.generated_from == common::field_type::AccountingField::Accounting.as_str()
            && matches!(common::field_type::FieldType::parse(&column.field_type),
                Ok(common::field_type::FieldType::Link(target)) if target == "ledger_accounts"))
        ) { return Ok(false); }
        Ok(schema.columns.iter().any(|column| {
            column.generated && column.read_only
                && common::field_type::FieldType::parse(&column.field_type).ok() == Some(common::field_type::FieldType::Money)
                && schema.columns.iter().any(|source| source.name == column.generated_from
                    && common::field_type::FieldType::parse(&source.field_type).ok() == Some(common::field_type::FieldType::Money))
        }))
    }

    pub async fn post_accounting_table_data(
        &mut self,
        row: PostTableDataRequest,
        operation: PostOperation,
    ) -> Result<PostTableDataResponse> {
        let mut request = self.authenticated_request(common::proto::kompress::tables_data::PostAccountingTableDataRequest {
            row: Some(row),
        })?;
        operation.add_metadata(&mut request)?;
        Ok(self.tables_data_client.post_accounting_table_data(request).await?.into_inner())
    }

    pub async fn put_accounting_table_data(
        &mut self,
        update: PutTableDataRequest,
        affected_profiles: Option<Vec<String>>,
    ) -> Result<PutTableDataResponse> {
        let request = self.authenticated_request(common::proto::kompress::tables_data::PutAccountingTableDataRequest {
            update: Some(update),
            confirmed: affected_profiles.is_some(), expected_affected_profiles: affected_profiles.unwrap_or_default(),
        })?;
        Ok(self.tables_data_client.put_accounting_table_data(request).await?.into_inner())
    }

    pub async fn post_converted_table_data(
        &mut self,
        row: PostTableDataRequest,
        operation: PostOperation,
    ) -> Result<PostTableDataResponse> {
        let mut request = self.authenticated_request(common::proto::kompress::tables_data::PostConvertedTableDataRequest {
            row: Some(row),
        })?;
        operation.add_metadata(&mut request)?;
        Ok(self.tables_data_client.post_converted_table_data(request).await?.into_inner())
    }

    pub async fn put_converted_table_data(
        &mut self,
        update: PutTableDataRequest,
        affected_profiles: Option<Vec<String>>,
    ) -> Result<PutTableDataResponse> {
        let request = self.authenticated_request(common::proto::kompress::tables_data::PutConvertedTableDataRequest {
            update: Some(update),
            confirmed: affected_profiles.is_some(), expected_affected_profiles: affected_profiles.unwrap_or_default(),
        })?;
        Ok(self.tables_data_client.put_converted_table_data(request).await?.into_inner())
    }

    pub async fn post_table_data(
        &mut self,
        profile_name: String,
        table_name: String,
        data: HashMap<String, CellWrite>,
        operation: PostOperation,
    ) -> Result<PostTableDataResponse> {
        let grpc_request = PostTableDataRequest {
            profile_name,
            table_name,
            data,
        };
        let mut request = self.authenticated_request(grpc_request)?;
        operation.add_metadata(&mut request)?;
        let response = self
            .tables_data_client
            .post_table_data(request)
            .await
            .context("gRPC PostTableData call failed")?;
        Ok(response.into_inner())
    }

    pub async fn begin_table_data_import(
        &mut self,
        profile_name: String,
    ) -> Result<BeginTableDataImportResponse> {
        let request = self.authenticated_request(BeginTableDataImportRequest { profile_name })?;
        Ok(self
            .tables_data_client
            .begin_table_data_import(request)
            .await
            .context("gRPC BeginTableDataImport call failed")?
            .into_inner())
    }

    pub async fn stage_table_data_import(
        &mut self,
        request: StageTableDataImportRequest,
    ) -> Result<StageTableDataImportResponse> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .tables_data_client
            .stage_table_data_import(request)
            .await
            .context("gRPC StageTableDataImport call failed")?
            .into_inner())
    }

    pub async fn commit_table_data_import(
        &mut self,
        import_id: String,
    ) -> Result<CommitTableDataImportResponse> {
        for attempt in 0..2 {
            let request = self.authenticated_request(CommitTableDataImportRequest {
                import_id: import_id.clone(),
            })?;
            match self
                .tables_data_client
                .commit_table_data_import(request)
                .await
            {
                Ok(response) => return Ok(response.into_inner()),
                Err(status) if attempt == 0 && retryable_write_status(status.code()) => {}
                Err(status) => {
                    return Err(status).context("gRPC CommitTableDataImport call failed");
                }
            }
        }
        unreachable!("the commit retry loop returns on its second attempt")
    }

    pub async fn abort_table_data_import(
        &mut self,
        import_id: String,
    ) -> Result<AbortTableDataImportResponse> {
        let request = self.authenticated_request(AbortTableDataImportRequest { import_id })?;
        Ok(self
            .tables_data_client
            .abort_table_data_import(request)
            .await
            .context("gRPC AbortTableDataImport call failed")?
            .into_inner())
    }

    pub async fn put_table_data(
        &mut self,
        profile_name: String,
        table_name: String,
        id: i64,
        data: HashMap<String, CellWrite>,
        expected_revision: i64,
    ) -> Result<PutTableDataResponse> {
        let grpc_request = PutTableDataRequest {
            profile_name,
            table_name,
            id,
            data,
            expected_revision,
        };
        let request = self.authenticated_request(grpc_request)?;
        let response = self
            .tables_data_client
            .put_table_data(request)
            .await
            .context("gRPC PutTableData call failed")?;
        Ok(response.into_inner())
    }

    pub async fn put_table_data_confirmed(
        &mut self,
        profile_name: String,
        table_name: String,
        id: i64,
        data: HashMap<String, CellWrite>,
        expected_revision: i64,
        expected_affected_profiles: Vec<String>,
    ) -> Result<PutTableDataResponse> {
        self.put_reviewed_table_data(PutTableDataConfirmedRequest {
            change_review: None,
            update: Some(PutTableDataRequest {
                profile_name,
                table_name,
                id,
                data,
                expected_revision,
            }),
            expected_affected_profiles,
        }).await
    }

    pub async fn preview_record_change(
        &mut self,
        request: PutTableDataConfirmedRequest,
    ) -> Result<RecordChangePreview> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .tables_data_client
            .preview_record_change(request)
            .await
            .context("gRPC PreviewRecordChange call failed")?
            .into_inner())
    }

    pub async fn put_reviewed_table_data(
        &mut self,
        request: PutTableDataConfirmedRequest,
    ) -> Result<PutTableDataResponse> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .tables_data_client
            .put_table_data_confirmed(request)
            .await
            .context("gRPC confirmed PutTableData call failed")?
            .into_inner())
    }

    pub async fn get_table_update_impact(
        &mut self,
        request: TableUpdateImpactRequest,
    ) -> Result<TableUpdateImpactResponse> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .tables_data_client
            .get_table_update_impact(request)
            .await
            .context("gRPC table update impact call failed")?
            .into_inner())
    }

    pub async fn save_row_version(
        &mut self,
        request: SaveRowVersionRequest,
    ) -> Result<SaveRowVersionResponse> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .tables_data_client
            .save_row_version(request)
            .await
            .context("gRPC save row version call failed")?
            .into_inner())
    }

    pub async fn prepare_document(
        &mut self,
        request: PrepareDocumentRequest,
    ) -> Result<PrepareDocumentResponse> {
        let request = self.authenticated_request(request)?;
        let response = self
            .document_data_client
            .prepare_document(request)
            .await
            .context("gRPC PrepareDocument call failed")?;
        Ok(response.into_inner())
    }

    pub async fn get_record_document(
        &mut self,
        request: PrepareDocumentRequest,
    ) -> Result<GetDocumentResponse> {
        let request = self.authenticated_request(request)?;
        let response = self
            .document_data_client
            .get_record_document(request)
            .await
            .context("gRPC GetRecordDocument call failed")?;
        Ok(response.into_inner())
    }

    pub async fn refresh_document_draft(
        &mut self,
        request: RefreshDocumentDraftRequest,
    ) -> Result<GetDocumentResponse> {
        let request = self.authenticated_request(request)?;
        let response = self
            .document_data_client
            .refresh_document_draft(request)
            .await
            .context("gRPC RefreshDocumentDraft call failed")?;
        Ok(response.into_inner())
    }

    pub async fn discard_document_draft(
        &mut self,
        request: DocumentRevisionRequest,
    ) -> Result<GetDocumentResponse> {
        let request = self.authenticated_request(request)?;
        let response = self
            .document_data_client
            .discard_document_draft(request)
            .await
            .context("gRPC DiscardDocumentDraft call failed")?;
        Ok(response.into_inner())
    }

    pub async fn list_enabled_document_templates(
        &mut self,
        profile_name: String,
    ) -> Result<ListDocumentTemplatesResponse> {
        let request =
            self.authenticated_request(ListEnabledDocumentTemplatesRequest { profile_name })?;
        let response = self
            .document_data_client
            .list_enabled_document_templates(request)
            .await
            .context("gRPC ListEnabledDocumentTemplates call failed")?;
        Ok(response.into_inner())
    }

    pub async fn list_document_templates(
        &mut self,
        format: common::proto::kompress::document_data::DocumentFormat,
        search: String,
        limit: u32,
    ) -> Result<ListDocumentTemplatesResponse> {
        let request = self.authenticated_request(ListDocumentTemplatesRequest {
            search,
            limit,
            format: format.into(),
        })?;
        let response = self
            .document_data_client
            .list_document_templates(request)
            .await
            .context("gRPC ListDocumentTemplates call failed")?;
        Ok(response.into_inner())
    }

    pub async fn register_document_template(
        &mut self,
        request: RegisterDocumentTemplateRequest,
    ) -> Result<RegisterDocumentTemplateResponse> {
        let request = self.authenticated_request(request)?;
        let response = self
            .document_data_client
            .register_document_template(request)
            .await
            .context("gRPC RegisterDocumentTemplate call failed")?;
        Ok(response.into_inner())
    }

    pub async fn get_documents(
        &mut self,
        request: GetDocumentsRequest,
    ) -> Result<GetDocumentsResponse> {
        let request = self.authenticated_request(request)?;
        let response = self
            .document_data_client
            .get_documents(request)
            .await
            .context("gRPC GetDocuments call failed")?;
        Ok(response.into_inner())
    }

    pub async fn get_document(
        &mut self,
        request: GetDocumentRequest,
    ) -> Result<GetDocumentResponse> {
        let request = self.authenticated_request(request)?;
        let response = self
            .document_data_client
            .get_document(request)
            .await
            .context("gRPC GetDocument call failed")?;
        Ok(response.into_inner())
    }

    pub async fn get_document_version(
        &mut self,
        request: GetDocumentVersionRequest,
    ) -> Result<GetDocumentVersionResponse> {
        let request = self.authenticated_request(request)?;
        let response = self
            .document_data_client
            .get_document_version(request)
            .await
            .context("gRPC GetDocumentVersion call failed")?;
        Ok(response.into_inner())
    }

    pub async fn get_document_template_version(
        &mut self,
        request: GetDocumentTemplateVersionRequest,
    ) -> Result<GetDocumentTemplateVersionResponse> {
        let request = self.authenticated_request(request)?;
        let response = self
            .document_data_client
            .get_document_template_version(request)
            .await
            .context("gRPC GetDocumentTemplateVersion call failed")?;
        Ok(response.into_inner())
    }

    pub async fn get_document_output(
        &mut self,
        request: DocumentRevisionRequest,
    ) -> Result<common::proto::kompress::document_data::DocumentOutput> {
        let request = self.authenticated_request(request)?;
        let response = self
            .document_data_client
            .get_document_output(request)
            .await
            .context("gRPC get_document_output call failed")?;
        Ok(response.into_inner())
    }

    pub async fn finalize_document(
        &mut self,
        request: common::proto::kompress::document_data::FinalizeDocumentRequest,
    ) -> Result<common::proto::kompress::document_data::FinalizeDocumentResponse> {
        let request = self.authenticated_request(request)?;
        let response = self
            .document_data_client
            .finalize_document(request)
            .await
            .context("gRPC finalize_document call failed")?;
        Ok(response.into_inner())
    }

    pub async fn search(
        &mut self,
        profile_name: String,
        table_name: Option<String>,
        free_query: String,
        must: Vec<ColumnConstraint>,
        linked: Vec<LinkedConstraint>,
        children: Vec<ChildConstraint>,
        limit: Option<u32>,
        offset: Option<u32>,
        order: Option<SearchOrder>,
    ) -> Result<SearchResponse> {
        let request = self.authenticated_request(SearchRequest {
            profile_name,
            table_name,
            free_query,
            must,
            linked,
            children,
            limit,
            offset,
            order,
            version_scope: 0,
        })?;
        self.search_client.search(request).await
    }

    pub async fn get_filtered_table_row(
        &mut self,
        profile_name: String,
        table_name: String,
        free_query: String,
        must: Vec<ColumnConstraint>,
        linked: Vec<LinkedConstraint>,
        children: Vec<ChildConstraint>,
        offset: u32,
        order: Option<SearchOrder>,
    ) -> Result<GetTableDataResponse> {
        let request = self.authenticated_request(SearchRequest {
            profile_name,
            table_name: Some(table_name),
            free_query,
            must,
            linked,
            children,
            limit: Some(1),
            offset: Some(offset),
            order,
            version_scope: 0,
        })?;
        self.search_client.get_filtered_row(request).await
    }

    pub async fn count_table_rows_batch(
        &mut self,
        profile_name: String,
        rows: Vec<(String, String, String)>,
    ) -> Vec<std::result::Result<u64, String>> {
        let mut counts = Vec::with_capacity(rows.len());
        for chunk in rows.chunks(64) {
            let result = async {
                let request = self.authenticated_request(
                    common::proto::kompress::search::BatchCountRequest {
                        requests: chunk
                            .iter()
                            .map(|(table, column, value)| SearchRequest {
                                profile_name: profile_name.clone(),
                                table_name: Some(table.clone()),
                                must: vec![ColumnConstraint {
                                    column: column.clone(),
                                    query: value.clone(),
                                    mode: MatchMode::Exact as i32,
                                }],
                                linked: Vec::new(),
                                children: Vec::new(),
                                ..Default::default()
                            })
                            .collect(),
                    },
                )?;
                self.search_client.batch_count(request).await
            }
            .await;
            match result {
                Ok(results) => counts.extend(results),
                Err(error) => counts.extend((0..chunk.len()).map(|_| Err(error.to_string()))),
            }
        }
        counts
    }

    pub async fn count_table_rows(
        &mut self,
        profile_name: String,
        table_name: String,
        column: String,
        value: String,
    ) -> Result<u64> {
        self.count_search_rows(
            profile_name,
            table_name,
            String::new(),
            vec![ColumnConstraint {
                column,
                query: value,
                mode: MatchMode::Exact as i32,
            }],
            Vec::new(),
            Vec::new(),
        )
        .await
    }

    pub async fn count_search_rows(
        &mut self,
        profile_name: String,
        table_name: String,
        free_query: String,
        constraints: Vec<ColumnConstraint>,
        linked: Vec<LinkedConstraint>,
        children: Vec<ChildConstraint>,
    ) -> Result<u64> {
        let request = self.authenticated_request(SearchRequest {
            profile_name,
            table_name: Some(table_name),
            free_query,
            must: constraints,
            linked,
            children,
            limit: None,
            offset: None,
            order: None,
            version_scope: 0,
        })?;
        let response = self
            .search_client
            .count(request)
            .await
            .context("gRPC child relationship count search failed")?;
        Ok(response.count)
    }

    pub async fn get_table_data_for_navigation(
        &mut self,
        profile_name: String,
        table_name: String,
        record_id: i64,
        navigation_mode: RowNavigationMode,
    ) -> Result<GetTableDataResponse> {
        self.get_table_data_with_navigation(profile_name, table_name, record_id, navigation_mode)
            .await
    }

    pub async fn add_table_columns(
        &mut self,
        request: common::proto::kompress::table_definition::AddTableColumnsRequest,
    ) -> Result<TableDefinitionResponse> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .table_definition_client
            .add_table_columns(request)
            .await
            .context("gRPC AddTableColumns call failed")?
            .into_inner())
    }

    pub async fn get_table_deletion_plan(
        &mut self,
        request: common::proto::kompress::table_definition::GetTableDeletionPlanRequest,
    ) -> Result<common::proto::kompress::table_definition::TableDeletionPlan> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .table_definition_client
            .get_table_deletion_plan(request)
            .await
            .context("gRPC GetTableDeletionPlan call failed")?
            .into_inner())
    }

    pub async fn delete_table(
        &mut self,
        request: common::proto::kompress::table_definition::DeleteTableRequest,
    ) -> Result<common::proto::kompress::table_definition::DeleteTableResponse> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .table_definition_client
            .delete_table(request)
            .await
            .context("gRPC DeleteTable call failed")?
            .into_inner())
    }

    pub async fn delete_profile(
        &mut self,
        request: common::proto::kompress::table_definition::DeleteProfileRequest,
    ) -> Result<common::proto::kompress::table_definition::DeleteProfileResponse> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .table_definition_client
            .delete_profile(request)
            .await
            .context("gRPC DeleteProfile call failed")?
            .into_inner())
    }

    pub async fn create_profile(
        &mut self,
        req: common::proto::kompress::table_definition::CreateProfileRequest,
    ) -> Result<common::proto::kompress::table_definition::CreateProfileResponse> {
        let request = self.authenticated_request(req)?;
        Ok(self
            .table_definition_client
            .create_profile(request)
            .await
            .context("gRPC CreateProfile call failed")?
            .into_inner())
    }

    pub async fn copy_profile(
        &mut self,
        request: common::proto::kompress::table_definition::CopyProfileRequest,
    ) -> Result<common::proto::kompress::table_definition::CopyProfileResponse> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .table_definition_client
            .copy_profile(request)
            .await
            .context("gRPC CopyProfile call failed")?
            .into_inner())
    }

    pub async fn export_profile_blueprint(
        &mut self,
        request: common::proto::kompress::table_definition::ExportProfileBlueprintRequest,
    ) -> Result<common::proto::kompress::table_definition::ExportProfileBlueprintResponse> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .table_definition_client
            .export_profile_blueprint(request)
            .await
            .context("gRPC ExportProfileBlueprint call failed")?
            .into_inner())
    }

    pub async fn plan_profile_blueprint_import(
        &mut self,
        request: common::proto::kompress::table_definition::PlanProfileBlueprintImportRequest,
    ) -> Result<common::proto::kompress::table_definition::PlanProfileBlueprintImportResponse> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .table_definition_client
            .plan_profile_blueprint_import(request)
            .await
            .context("gRPC PlanProfileBlueprintImport call failed")?
            .into_inner())
    }

    pub async fn import_profile_blueprint(
        &mut self,
        request: common::proto::kompress::table_definition::ImportProfileBlueprintRequest,
    ) -> Result<common::proto::kompress::table_definition::ImportProfileBlueprintResponse> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .table_definition_client
            .import_profile_blueprint(request)
            .await
            .context("gRPC ImportProfileBlueprint call failed")?
            .into_inner())
    }

    pub async fn get_alias_change_history(
        &mut self,
        request: common::proto::kompress::table_definition::GetAliasChangeHistoryRequest,
    ) -> Result<common::proto::kompress::table_definition::GetAliasChangeHistoryResponse> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .table_definition_client
            .get_alias_change_history(request)
            .await
            .context("gRPC GetAliasChangeHistory call failed")?
            .into_inner())
    }

    pub async fn create_invoice_template_table(
        &mut self,
        request: common::proto::kompress::table_definition::CreateInvoiceTemplateTableRequest,
    ) -> Result<CreateInvoiceTemplateTableResponse> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .table_definition_client
            .create_invoice_template_table(request)
            .await
            .context("gRPC CreateInvoiceTemplateTable call failed")?
            .into_inner())
    }

    pub async fn apply_invoice_template_table(
        &mut self,
        request: ApplyInvoiceTemplateTableRequest,
    ) -> Result<CreateInvoiceTemplateTableResponse> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .table_definition_client
            .apply_invoice_template_table(request)
            .await
            .context("gRPC ApplyInvoiceTemplateTable call failed")?
            .into_inner())
    }

    pub async fn list_rate_sources(
        &mut self,
    ) -> Result<common::proto::kompress::exchange_rates::ListRateSourcesResponse> {
        let request = self.authenticated_request(Empty::default())?;
        Ok(self
            .exchange_rate_client
            .list_rate_sources(request)
            .await
            .context("gRPC ListRateSources call failed")?
            .into_inner())
    }

    pub async fn preview_direct_conversion(
        &mut self,
        request: common::proto::kompress::exchange_rates::PreviewDirectConversionRequest,
    ) -> Result<common::proto::kompress::exchange_rates::PreviewDirectConversionResponse> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .exchange_rate_client
            .preview_direct_conversion(request)
            .await
            .context("gRPC PreviewDirectConversion call failed")?
            .into_inner())
    }

    pub async fn list_waiting_conversions(
        &mut self,
        profile_name: String,
    ) -> Result<common::proto::kompress::exchange_rates::ListWaitingConversionsResponse> {
        let request = self.authenticated_request(common::proto::kompress::exchange_rates::WaitingConversionsRequest { profile_name })?;
        Ok(self.exchange_rate_client.list_waiting_conversions(request).await?.into_inner())
    }

    pub async fn list_changed_rates(
        &mut self,
        request: common::proto::kompress::exchange_rates::ListChangedRatesRequest,
    ) -> Result<common::proto::kompress::exchange_rates::ListChangedRatesResponse> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .exchange_rate_client
            .list_changed_rates(request)
            .await
            .context("gRPC ListChangedRates call failed")?
            .into_inner())
    }

    pub async fn list_custom_rate_usage(
        &mut self,
        request: common::proto::kompress::exchange_rates::ListCustomRateUsageRequest,
    ) -> Result<common::proto::kompress::exchange_rates::ListCustomRateUsageResponse> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .exchange_rate_client
            .list_custom_rate_usage(request)
            .await
            .context("gRPC ListCustomRateUsage call failed")?
            .into_inner())
    }

    pub async fn list_conversion_evidence(
        &mut self,
        request: common::proto::kompress::exchange_rates::ListConversionEvidenceRequest,
    ) -> Result<common::proto::kompress::exchange_rates::ListConversionEvidenceResponse> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .exchange_rate_client
            .list_conversion_evidence(request)
            .await
            .context("gRPC ListConversionEvidence call failed")?
            .into_inner())
    }

    pub async fn get_ecb_pipeline_status(
        &mut self,
        batch_limit: i32,
    ) -> Result<common::proto::kompress::ecb::GetEcbPipelineStatusResponse> {
        let request =
            self.authenticated_request(common::proto::kompress::ecb::GetEcbPipelineStatusRequest {
                batch_limit,
            })?;
        Ok(self
            .ecb_client
            .get_ecb_pipeline_status(request)
            .await
            .context("gRPC GetEcbPipelineStatus call failed")?
            .into_inner())
    }

    pub async fn get_analytics_catalog(
        &mut self,
        profile_name: String,
    ) -> Result<common::proto::kompress::analytics::GetAnalyticsCatalogResponse> {
        let request = self.authenticated_request(
            common::proto::kompress::analytics::GetAnalyticsCatalogRequest { profile_name },
        )?;
        Ok(self
            .analytics_client
            .get_analytics_catalog(request)
            .await
            .context("gRPC GetAnalyticsCatalog call failed")?
            .into_inner())
    }

    pub async fn execute_analytics_query(
        &mut self,
        profile_name: String,
        sql: String,
        max_rows: u32,
    ) -> Result<tonic::codec::Streaming<common::proto::kompress::analytics::AnalyticsResultBatch>>
    {
        let request = self.authenticated_request(
            common::proto::kompress::analytics::ExecuteAnalyticsQueryRequest {
                profile_name,
                sql,
                max_rows,
            },
        )?;
        Ok(self
            .analytics_client
            .execute_analytics_query(request)
            .await
            .context("gRPC ExecuteAnalyticsQuery call failed")?
            .into_inner())
    }

    pub async fn search_versions(
        &mut self,
        profile_name: String,
        table_name: Option<String>,
        free_query: String,
        limit: Option<u32>,
        offset: Option<u32>,
        version_scope: common::proto::kompress::search::SearchVersionScope,
    ) -> Result<SearchResponse> {
        let request = self.authenticated_request(SearchRequest {
            profile_name,
            table_name,
            free_query,
            must: Vec::new(),
            linked: Vec::new(),
            children: Vec::new(),
            limit,
            offset,
            order: None,
            version_scope: version_scope as i32,
        })?;
        self.search_client.search(request).await
    }

    pub async fn search_table(
        &mut self,
        request: common::proto::kompress::search2::Search2Request,
    ) -> Result<common::proto::kompress::search2::Search2Response> {
        let request = self.authenticated_request(request)?;
        Ok(self
            .search2_client
            .search_table(request)
            .await
            .context("gRPC SearchTable call failed")?
            .into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::{PostOperation, request_with_auth_token};
    use tonic::Request;
    use uuid::Uuid;

    #[test]
    fn post_operation_adds_required_grpc_metadata() {
        let operation = PostOperation {
            idempotency_key: Uuid::parse_str("1c32db5c-b7af-4427-bf6e-8f48f75d26bd").unwrap(),
            created_at: "2026-07-30T12:00:00Z".parse().unwrap(),
        };
        let mut request = Request::new(());

        operation.add_metadata(&mut request).unwrap();

        assert_eq!(
            request
                .metadata()
                .get("idempotency-key")
                .unwrap()
                .to_str()
                .unwrap(),
            "1c32db5c-b7af-4427-bf6e-8f48f75d26bd"
        );
        assert_eq!(
            request
                .metadata()
                .get("operation-created-at")
                .unwrap()
                .to_str()
                .unwrap(),
            "2026-07-30T12:00:00Z"
        );
    }

    #[test]
    fn authenticated_request_adds_bearer_token() {
        let request = request_with_auth_token(Some("access-token"), ()).unwrap();

        assert_eq!(
            request
                .metadata()
                .get("authorization")
                .unwrap()
                .to_str()
                .unwrap(),
            "Bearer access-token"
        );
    }

    #[test]
    fn authenticated_request_requires_token() {
        let error = request_with_auth_token(None, ()).unwrap_err();

        assert_eq!(
            error.to_string(),
            "Authentication is required for this request"
        );
    }
}
