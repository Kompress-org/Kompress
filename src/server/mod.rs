// src/server/mod.rs
use tonic::{Request, Response, Status};
use crate::db;
use crate::adresar::handlers::create_adresar;
use crate::proto::multieko2::{
    AdresarRequest, AdresarResponse,
    adresar_server::{Adresar, AdresarServer},
};

pub struct AdresarService {
    db_pool: sqlx::PgPool,
}

#[tonic::async_trait]
impl Adresar for AdresarService {
    async fn create_adresar(
        &self,
        request: Request<AdresarRequest>,
    ) -> Result<Response<AdresarResponse>, Status> {
        let response = create_adresar(&self.db_pool, request.into_inner()).await?;
        Ok(Response::new(response))
    }
}

pub async fn run_server(db_pool: sqlx::PgPool) -> Result<(), Box<dyn std::error::Error>> {
    let addr = "[::1]:50051".parse()?;
    let adresar_service = AdresarService { db_pool: db_pool.clone() };

    println!("Server listening on {}", addr);

    tonic::transport::Server::builder()
        .add_service(AdresarServer::new(adresar_service))
        .serve(addr)
        .await?;

    Ok(())
}
