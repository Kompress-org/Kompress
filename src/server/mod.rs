use tonic::{Request, Response, Status};
use crate::{db, proto::api::*};

pub struct AccountingService {
    db_pool: sqlx::PgPool,
}

#[tonic::async_trait]
impl accounting_server::Accounting for AccountingService {
    async fn create_account(
        &self,
        request: Request<CreateAccountRequest>,
    ) -> Result<Response<CreateAccountResponse>, Status> {
        // Database implementation
    }
}

pub async fn run_server(pool: sqlx::PgPool) -> Result<(), Box<dyn std::error::Error>> {
    let addr = "[::1]:50051".parse()?;
    tonic::transport::Server::builder()
        .add_service(accounting_server::AccountingServer::new(
            AccountingService { db_pool: pool }
        ))
        .serve(addr)
        .await?;
    Ok(())
}
