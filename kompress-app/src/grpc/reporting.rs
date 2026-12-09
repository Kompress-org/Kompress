use super::GrpcClient;
use anyhow::{Context, Result};
use common::proto::kompress::analytics::{reporting_service_client::ReportingServiceClient, *};

impl GrpcClient {
    pub async fn list_report_assets(
        &mut self,
        request: ListReportAssetsRequest,
    ) -> Result<ListReportAssetsResponse> {
        let request = self.authenticated_request(request)?;
        let response = ReportingServiceClient::new(self.channel.clone())
            .list_assets(request)
            .await
            .context("gRPC ReportingService list_assets call failed")?;
        Ok(response.into_inner())
    }

    pub async fn get_report_asset(
        &mut self,
        request: GetReportAssetRequest,
    ) -> Result<ReportAsset> {
        let request = self.authenticated_request(request)?;
        let response = ReportingServiceClient::new(self.channel.clone())
            .get_asset(request)
            .await
            .context("gRPC ReportingService get_asset call failed")?;
        Ok(response.into_inner())
    }

    pub async fn save_report_draft(
        &mut self,
        request: SaveReportDraftRequest,
    ) -> Result<ReportAsset> {
        let request = self.authenticated_request(request)?;
        let response = ReportingServiceClient::new(self.channel.clone())
            .save_draft(request)
            .await
            .context("gRPC ReportingService save_draft call failed")?;
        Ok(response.into_inner())
    }

    pub async fn validate_report(&mut self, request: ValidateReportRequest) -> Result<ReportAsset> {
        let request = self.authenticated_request(request)?;
        let response = ReportingServiceClient::new(self.channel.clone())
            .validate(request)
            .await
            .context("gRPC ReportingService validate call failed")?;
        Ok(response.into_inner())
    }

    pub async fn publish_report(&mut self, request: PublishReportRequest) -> Result<ReportAsset> {
        let request = self.authenticated_request(request)?;
        let response = ReportingServiceClient::new(self.channel.clone())
            .publish(request)
            .await
            .context("gRPC ReportingService publish call failed")?;
        Ok(response.into_inner())
    }

    pub async fn list_report_versions(
        &mut self,
        request: ReportAssetRef,
    ) -> Result<ListReportVersionsResponse> {
        let request = self.authenticated_request(request)?;
        let response = ReportingServiceClient::new(self.channel.clone())
            .list_versions(request)
            .await
            .context("gRPC ReportingService list_versions call failed")?;
        Ok(response.into_inner())
    }

    pub async fn restore_report_draft(
        &mut self,
        request: RestoreReportDraftRequest,
    ) -> Result<ReportAsset> {
        let request = self.authenticated_request(request)?;
        let response = ReportingServiceClient::new(self.channel.clone())
            .restore_draft(request)
            .await
            .context("gRPC ReportingService restore_draft call failed")?;
        Ok(response.into_inner())
    }

    pub async fn set_report_archived(
        &mut self,
        request: SetReportArchivedRequest,
    ) -> Result<ReportAsset> {
        let request = self.authenticated_request(request)?;
        let response = ReportingServiceClient::new(self.channel.clone())
            .set_archived(request)
            .await
            .context("gRPC ReportingService set_archived call failed")?;
        Ok(response.into_inner())
    }

    pub async fn delete_report_asset(
        &mut self,
        request: DeleteReportAssetRequest,
    ) -> Result<ReportMutationResult> {
        let request = self.authenticated_request(request)?;
        let response = ReportingServiceClient::new(self.channel.clone())
            .delete_asset(request)
            .await
            .context("gRPC ReportingService delete_asset call failed")?;
        Ok(response.into_inner())
    }

    pub async fn get_report_personal_views(
        &mut self,
        request: ReportAssetRef,
    ) -> Result<GetReportPersonalViewsResponse> {
        let request = self.authenticated_request(request)?;
        let response = ReportingServiceClient::new(self.channel.clone())
            .get_personal_views(request)
            .await
            .context("gRPC ReportingService get_personal_views call failed")?;
        Ok(response.into_inner())
    }

    pub async fn save_report_personal_view(
        &mut self,
        request: SaveReportPersonalViewRequest,
    ) -> Result<ReportPersonalView> {
        let request = self.authenticated_request(request)?;
        let response = ReportingServiceClient::new(self.channel.clone())
            .save_personal_view(request)
            .await
            .context("gRPC ReportingService save_personal_view call failed")?;
        Ok(response.into_inner())
    }

    pub async fn delete_report_personal_view(
        &mut self,
        request: DeleteReportPersonalViewRequest,
    ) -> Result<ReportMutationResult> {
        let request = self.authenticated_request(request)?;
        let response = ReportingServiceClient::new(self.channel.clone())
            .delete_personal_view(request)
            .await
            .context("gRPC ReportingService delete_personal_view call failed")?;
        Ok(response.into_inner())
    }

    pub async fn execute_report_dataset(
        &mut self,
        request: ExecuteReportDatasetRequest,
    ) -> Result<tonic::Streaming<AnalyticsResultBatch>> {
        let request = self.authenticated_request(request)?;
        let response = ReportingServiceClient::new(self.channel.clone())
            .execute_dataset(request)
            .await
            .context("gRPC ReportingService execute_dataset call failed")?;
        Ok(response.into_inner())
    }
}
