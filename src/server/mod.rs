// src/server/mod.rs
use tonic::{Request, Response, Status};
use tonic_reflection::server::Builder as ReflectionBuilder; // Import tonic-reflection
use crate::db;
use crate::adresar::handlers::{create_adresar, get_adresar};
use crate::proto::multieko2::{
    AdresarRequest, AdresarResponse, GetAdresarRequest,
    adresar_server::{Adresar, AdresarServer},
    FILE_DESCRIPTOR_SET, // Import the generated file descriptor set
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

    async fn get_adresar(
        &self,
        request: Request<GetAdresarRequest>,
    ) -> Result<Response<AdresarResponse>, Status> {
        let response = get_adresar(&self.db_pool, request.into_inner()).await?;
        Ok(Response::new(response))
    }
}

pub async fn run_server(db_pool: sqlx::PgPool) -> Result<(), Box<dyn std::error::Error>> {
    let addr = "[::1]:50051".parse()?;
    let adresar_service = AdresarService { db_pool: db_pool.clone() };

    println!("Server listening on {}", addr);

    // Enable reflection
    let reflection_service = ReflectionBuilder::configure()
        .register_encoded_file_descriptor_set(FILE_DESCRIPTOR_SET) // Register the file descriptor set
        .build()
        .unwrap();

    tonic::transport::Server::builder()
        .add_service(AdresarServer::new(adresar_service))
        .add_service(reflection_service) // Add the reflection service
        .serve(addr)
        .await?;

    Ok(())
}
